//! ManoSegura 3.1 — todo en Rust.
//!
//! Mano remota segura para asistentes de IA: una ventana, un monitor, tu
//! permiso, pocos tokens. Dos ratones en pantalla: el tuyo intacto y el de
//! la IA, una mano con guante y ojos que sigue su punto de acción desde
//! arriba. Control total y administrador solo si el dueño los activa, con
//! caducidad; la contraseña la escribe siempre el usuario en el aviso del
//! sistema operativo (UAC / polkit / sudo), ManoSegura nunca la ve.

mod estado;
mod idiomas;
mod interfaz;
mod logica;
mod mano;
mod plataforma;
mod vistas;

use estado::{ahora_unix, auditar, dir_estado, Config, Estado};
use logica::{ClaseConsola, Gesto, Nivel, Paso, Rect};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = "3.1.0";

struct Opciones {
    dry_run: bool,
    compact: bool,
    token: Option<String>,
    args: Vec<String>,
}

fn main() -> ExitCode {
    let crudos: Vec<String> = std::env::args().skip(1).collect();
    let mut op = Opciones { dry_run: false, compact: false, token: None, args: Vec::new() };
    let mut i = 0;
    while i < crudos.len() {
        match crudos[i].as_str() {
            "--dry-run" => op.dry_run = true,
            "--compact" => op.compact = true,
            "--token" => {
                i += 1;
                op.token = crudos.get(i).cloned();
            }
            otro => op.args.push(otro.to_string()),
        }
        i += 1;
    }
    let comando = op.args.first().map(|s| s.to_lowercase()).unwrap_or_else(|| "panel".into());
    let resto: Vec<String> = op.args.iter().skip(1).cloned().collect();
    match ejecutar(&comando, &resto, &op) {
        Ok(salida) => {
            if !salida.is_empty() {
                println!("{salida}");
            }
            ExitCode::from(0)
        }
        Err((codigo, mensaje)) => {
            if op.compact {
                println!("{}", logica::respuesta_compacta(&json!({"ok": false, "cmd": comando, "error": mensaje})));
            } else {
                eprintln!("{mensaje}");
            }
            ExitCode::from(codigo)
        }
    }
}

type Fallo = (u8, String);
fn rechazado(m: impl Into<String>) -> Fallo {
    (2, m.into())
}
fn cancelado(m: impl Into<String>) -> Fallo {
    (3, m.into())
}

fn cargar() -> (PathBuf, Config, Estado) {
    let dir = dir_estado();
    let config = Config::cargar(&dir.join("config.json"));
    let estado = Estado::cargar(&dir);
    (dir, config, estado)
}

fn guardar(dir: &Path, estado: &Estado) {
    let _ = estado.guardar(dir);
}

/// Comprueba token, desactivada/pausa, nivel máximo, solo-lectura y pide
/// consentimiento si no hay sesión vigente de ese nivel.
fn exigir_permiso(
    dir: &Path,
    config: &Config,
    estado: &mut Estado,
    op: &Opciones,
    comando: &str,
    descripcion: &str,
) -> Result<Nivel, Fallo> {
    if config.requerir_token {
        let esperado = std::fs::read_to_string(dir.join("state").join("token.txt"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let dado = op
            .token
            .clone()
            .or_else(|| std::env::var("MANOSEGURA_TOKEN").ok())
            .unwrap_or_default();
        if esperado.is_empty() || dado != esperado {
            return Err(rechazado("Token local incorrecto o ausente (RequerirToken está activado)."));
        }
    }
    if estado.desactivada {
        return Err(rechazado("ManoSegura está desactivada (pánico). El dueño debe reactivarla con `enable`."));
    }
    if estado.pausada {
        return Err(rechazado("ManoSegura está en pausa. El dueño debe reanudarla desde el panel o con `resume`."));
    }
    let nivel = logica::nivel_comando(comando).unwrap_or(Nivel::Control);
    if !logica::nivel_permitido(Some(nivel), config.nivel_maximo(), config.solo_lectura) {
        return Err(rechazado(format!(
            "Nivel «{}» no permitido (NivelMaximo={}, SoloLectura={}).",
            nivel.nombre(),
            config.nivel_maximo().nombre(),
            config.solo_lectura
        )));
    }
    if op.dry_run || estado.sesion_valida(nivel, ahora_unix()) {
        return Ok(nivel);
    }
    estado.gesto = Gesto::Espera.nombre().to_string();
    estado.mirando = "pidiendo permiso al dueño".into();
    guardar(dir, estado);
    let ok = plataforma::consentimiento(
        "ManoSegura — permiso",
        &format!("La IA quiere: {descripcion}\nNivel: {}. ¿Permitir esta acción y las de este nivel durante {} min?", nivel.nombre(), config.sesion_minutos),
        config.confirm_timeout_sec as u64,
    );
    if !ok {
        let _ = auditar(dir, comando, nivel.nombre(), ambito(estado), estado.admin_activo(ahora_unix()), "cancelado por el dueño");
        return Err(cancelado("Cancelado por el dueño (o sin diálogo de permiso disponible)."));
    }
    estado.nivel_sesion = Some(nivel);
    estado.sesion_hasta = ahora_unix() + (config.sesion_minutos.min(config.trust_max_minutes) as f64) * 60.0;
    guardar(dir, estado);
    Ok(nivel)
}

fn ambito(estado: &Estado) -> &'static str {
    if estado.total_activo(ahora_unix()) {
        "total"
    } else {
        "ventana"
    }
}

fn registrar(dir: &Path, estado: &mut Estado, comando: &str, nivel: Nivel, x: i32, y: i32, mirando: &str) {
    estado.gesto = logica::gesto_accion(comando).nombre().to_string();
    estado.mano_x = x;
    estado.mano_y = y;
    estado.mirando = mirando.to_string();
    estado.ultima_accion = comando.to_string();
    guardar(dir, estado);
    let _ = auditar(dir, comando, nivel.nombre(), ambito(estado), estado.admin_activo(ahora_unix()), "ok");
    plataforma::overlay_mano(logica::gesto_accion(comando), x, y, estado.mano_activa);
}

/// Zona autorizada actual: ventana enfocada o monitor de trabajo; en
/// control total, el monitor indicado o el primario.
fn zona_autorizada(config: &Config, estado: &Estado) -> Result<(Rect, String), Fallo> {
    let monitores = plataforma::monitores().map_err(rechazado)?;
    // Monitor de trabajo: el elegido con `monitor <n>`; si no hay, el de
    // `TargetMonitor` en config.json ("primary", un número o un nombre como
    // "HDMI-A-1"); si nada encaja, el primero.
    let por_defecto = logica::resolver_monitor(&config.target_monitor, &monitores).unwrap_or(0);
    if estado.total_activo(ahora_unix()) {
        let idx = estado.monitor.unwrap_or(por_defecto).min(monitores.len().saturating_sub(1));
        let m = monitores.get(idx).ok_or_else(|| rechazado("Sin monitores detectados (Sin lectura)."))?;
        return Ok((m.bounds, format!("monitor {} (control total)", m.nombre)));
    }
    if let Some(r) = estado.ventana_rect {
        return Ok((r, format!("ventana «{}»", estado.ventana_titulo)));
    }
    let idx = estado.monitor.unwrap_or(por_defecto).min(monitores.len().saturating_sub(1));
    let m = monitores.get(idx).ok_or_else(|| rechazado("Sin monitores detectados (Sin lectura)."))?;
    Ok((m.bounds, format!("monitor {}", m.nombre)))
}

fn ejecutar(comando: &str, args: &[String], op: &Opciones) -> Result<String, Fallo> {
    let (dir, config, mut estado) = cargar();
    match comando {
        "version" | "--version" | "-v" => Ok(format!("ManoSegura {VERSION} (Rust, {})", plataforma::nombre_sistema())),
        "help" | "--help" | "-h" | "ayuda" => Ok(ayuda()),
        "panel" => {
            abrir_panel();
            Ok(String::new())
        }
        "overlay" => {
            abrir_overlay();
            Ok(String::new())
        }
        "vistas" => generar_vistas(args.first().map(|s| s.as_str()).unwrap_or("vistas")),
        "status" => {
            let ahora = ahora_unix();
            let datos = json!({
                "ok": true, "cmd": "status", "version": VERSION,
                "sistema": plataforma::nombre_sistema(),
                "situacion": estado.situacion(ahora),
                "ambito": ambito(&estado), "total": estado.total_activo(ahora),
                "admin": estado.admin_activo(ahora), "es_admin_so": plataforma::es_admin(),
                "monitor": estado.monitor, "ventana": estado.ventana_titulo,
                "gesto": estado.gesto, "mano": estado.mano_activa,
                "mirando": estado.mirando,
                "herramientas_faltantes": plataforma::herramientas_faltantes(),
            });
            Ok(if op.compact { logica::respuesta_compacta(&datos) } else { serde_json::to_string_pretty(&datos).unwrap_or_default() })
        }
        "monitors" => {
            let monitores = plataforma::monitores().map_err(rechazado)?;
            let lista: Vec<Value> = monitores
                .iter()
                .enumerate()
                .map(|(i, m)| json!({"n": i, "nombre": m.nombre, "id": m.id, "x": m.bounds.x, "y": m.bounds.y, "w": m.bounds.w, "h": m.bounds.h, "primario": m.primario, "trabajo": estado.monitor == Some(i)}))
                .collect();
            let datos = json!({"ok": true, "cmd": "monitors", "n": lista.len(), "monitores": lista});
            Ok(if op.compact { logica::respuesta_compacta(&datos) } else { serde_json::to_string_pretty(&datos).unwrap_or_default() })
        }
        "list-windows" => {
            let ventanas = plataforma::ventanas().map_err(rechazado)?;
            let lista: Vec<Value> = ventanas
                .iter()
                .map(|v| json!({"id": v.id, "titulo": v.titulo, "x": v.rect.x, "y": v.rect.y, "w": v.rect.w, "h": v.rect.h, "monitor": v.monitor}))
                .collect();
            Ok(serde_json::to_string_pretty(&json!({"ok": true, "n": lista.len(), "ventanas": lista})).unwrap_or_default())
        }
        "monitor" => {
            let spec = args.join(" ");
            if spec.is_empty() {
                return Err(rechazado("monitor necesita número, nombre o ventana."));
            }
            let nivel = exigir_permiso(&dir, &config, &mut estado, op, "monitor", &format!("trabajar en el monitor «{spec}»"))?;
            let monitores = plataforma::monitores().map_err(rechazado)?;
            let idx = logica::resolver_monitor(&spec, &monitores)
                .or_else(|| {
                    plataforma::ventanas().ok().and_then(|vs| {
                        vs.iter()
                            .find(|v| v.titulo.to_lowercase().contains(&spec.to_lowercase()))
                            .and_then(|v| logica::monitor_de_rect(&v.rect, &monitores))
                    })
                })
                .ok_or_else(|| rechazado(format!("No se encontró el monitor «{spec}».")))?;
            estado.monitor = Some(idx);
            registrar(&dir, &mut estado, "monitor", nivel, monitores[idx].bounds.x, monitores[idx].bounds.y, &format!("monitor {}", monitores[idx].nombre));
            Ok(json!({"ok": true, "cmd": "monitor", "monitor": idx, "nombre": monitores[idx].nombre}).to_string())
        }
        "focus" => {
            let spec = args.join(" ");
            if spec.is_empty() {
                return Err(rechazado("focus necesita título o id de ventana."));
            }
            if logica::titulo_bloqueado(&spec, &config.extra_blocked_titles) {
                return Err(rechazado("Ventana bloqueada por seguridad (login/contraseña/correo/pagos)."));
            }
            let nivel = exigir_permiso(&dir, &config, &mut estado, op, "focus", &format!("enfocar la ventana «{spec}»"))?;
            let ventanas = plataforma::ventanas().map_err(rechazado)?;
            let ventana = ventanas
                .iter()
                .find(|v| v.id == spec || v.titulo.to_lowercase().contains(&spec.to_lowercase()))
                .ok_or_else(|| rechazado(format!("No se encontró la ventana «{spec}».")))?;
            if logica::titulo_bloqueado(&ventana.titulo, &config.extra_blocked_titles) {
                return Err(rechazado("Ventana bloqueada por seguridad (login/contraseña/correo/pagos)."));
            }
            if !estado.total_activo(ahora_unix()) {
                if let (Some(trabajo), Some(suyo)) = (estado.monitor, ventana.monitor) {
                    if trabajo != suyo {
                        estado.pausada = true;
                        guardar(&dir, &estado);
                        return Err(rechazado("Esa ventana está en otro monitor: ManoSegura se pausa y pide confirmación del dueño antes de seguir allí."));
                    }
                }
            }
            if !op.dry_run {
                plataforma::enfocar(ventana).map_err(rechazado)?;
            }
            estado.ventana_titulo = ventana.titulo.clone();
            estado.ventana_rect = Some(ventana.rect);
            if estado.monitor.is_none() {
                estado.monitor = ventana.monitor;
            }
            registrar(&dir, &mut estado, "focus", nivel, ventana.rect.x, ventana.rect.y, &format!("ventana «{}»", ventana.titulo));
            Ok(json!({"ok": true, "cmd": "focus", "ventana": ventana.titulo, "monitor": ventana.monitor}).to_string())
        }
        "screenshot" => captura(&dir, &config, &mut estado, op, args),
        "move" | "click" | "drag" | "scroll" | "move-eco" | "click-eco" | "click-name" => {
            raton(&dir, &config, &mut estado, op, comando, args)
        }
        "type" | "paste" | "key" => teclado(&dir, &config, &mut estado, op, comando, args),
        "tree" => {
            let nivel = exigir_permiso(&dir, &config, &mut estado, op, "tree", "leer el árbol de elementos de la ventana")?;
            let ventana = plataforma::VentanaInfo {
                id: String::new(),
                titulo: estado.ventana_titulo.clone(),
                rect: estado.ventana_rect.unwrap_or(Rect { x: 0, y: 0, w: 0, h: 0 }),
                monitor: estado.monitor,
            };
            let lineas = plataforma::arbol_texto(&ventana).map_err(rechazado)?;
            let (mx,my)=(estado.mano_x,estado.mano_y); registrar(&dir, &mut estado, "tree", nivel, mx, my, "árbol de elementos");
            Ok(lineas.join("\n"))
        }
        "console" | "check-console" | "console-list" => consola(&dir, &config, &mut estado, op, comando, args),
        "batch" => lote(&dir, &config, &mut estado, op, args),
        "open" => {
            if let Some(motivo) = logica::ambito_permite("open", estado.total_activo(ahora_unix())) {
                return Err(rechazado(motivo));
            }
            let app = args.join(" ");
            let nivel = exigir_permiso(&dir, &config, &mut estado, op, "open", &format!("abrir la aplicación «{app}»"))?;
            if !op.dry_run {
                plataforma::abrir_aplicacion(&app).map_err(rechazado)?;
            }
            let (mx,my)=(estado.mano_x,estado.mano_y); registrar(&dir, &mut estado, "open", nivel, mx, my, &format!("abriendo {app}"));
            Ok(json!({"ok": true, "cmd": "open", "app": app}).to_string())
        }
        "pause" => {
            estado.pausada = true;
            estado.gesto = Gesto::Espera.nombre().into();
            guardar(&dir, &estado);
            let _ = auditar(&dir, "pause", "control", ambito(&estado), estado.admin_activo(ahora_unix()), "ok");
            Ok(json!({"ok": true, "cmd": "pause"}).to_string())
        }
        "resume" => {
            estado.pausada = false;
            guardar(&dir, &estado);
            let _ = auditar(&dir, "resume", "control", ambito(&estado), estado.admin_activo(ahora_unix()), "ok");
            Ok(json!({"ok": true, "cmd": "resume"}).to_string())
        }
        "panic" => {
            estado.panico();
            guardar(&dir, &estado);
            let _ = auditar(&dir, "panic", "control", "ventana", false, "pánico: desactivada");
            plataforma::overlay_mano(Gesto::Oculta, 0, 0, false);
            Ok(json!({"ok": true, "cmd": "panic", "situacion": "desactivada"}).to_string())
        }
        "enable" => {
            if !op.dry_run
                && !plataforma::consentimiento("ManoSegura", "¿Reactivar ManoSegura tras el pánico?", config.confirm_timeout_sec as u64)
            {
                return Err(cancelado("Reactivación cancelada por el dueño."));
            }
            estado.desactivada = false;
            estado.pausada = false;
            guardar(&dir, &estado);
            let _ = auditar(&dir, "enable", "control", ambito(&estado), false, "ok");
            Ok(json!({"ok": true, "cmd": "enable"}).to_string())
        }
        "total" | "admin" => modo_dueno(&dir, &config, &mut estado, op, comando, args),
        "mano" => {
            match args.first().map(|s| s.as_str()) {
                Some("on") => estado.mano_activa = true,
                Some("off") => estado.mano_activa = false,
                Some("ojos-on") => estado.ojos_activos = true,
                Some("ojos-off") => estado.ojos_activos = false,
                Some("status") | None => {}
                Some(otro) => return Err(rechazado(format!("mano: opción no válida «{otro}» (on|off|ojos-on|ojos-off|status)"))),
            }
            guardar(&dir, &estado);
            Ok(json!({"ok": true, "cmd": "mano", "mano": estado.mano_activa, "ojos": estado.ojos_activos, "gesto": estado.gesto}).to_string())
        }
        "token-new" => {
            let token = logica::hash_bytes(format!("{}-{}", ahora_unix(), std::process::id()).as_bytes());
            let ruta = dir.join("state").join("token.txt");
            if let Some(p) = ruta.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            std::fs::write(&ruta, &token).map_err(|e| rechazado(format!("No se pudo guardar el token: {e}")))?;
            Ok(format!("Token local generado en {} (no lo compartas; activa RequerirToken en config.json).", ruta.display()))
        }
        "wait" => {
            let ms: u64 = args.first().and_then(|s| s.parse().ok()).unwrap_or(500).min(10_000);
            if !op.dry_run {
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
            Ok(json!({"ok": true, "cmd": "wait", "ms": ms}).to_string())
        }
        otro => Err(rechazado(format!("Comando no conocido: «{otro}». Prueba `manosegura help`."))),
    }
}

fn captura(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, args: &[String]) -> Result<String, Fallo> {
    let modo = args.first().map(|s| s.as_str()).unwrap_or("eco");
    let nivel = exigir_permiso(dir, config, estado, op, "screenshot", "capturar la zona autorizada")?;
    let (zona, descripcion) = zona_autorizada(config, estado)?;
    let rect = if modo == "zoom" {
        let n: Vec<i32> = args.iter().skip(1).take(4).map(|s| s.parse().unwrap_or(0)).collect();
        if n.len() < 4 || !logica::region_valida(n[0], n[1], n[2], n[3], zona.w, zona.h) {
            return Err(rechazado("screenshot zoom necesita x y w h dentro de la zona autorizada."));
        }
        Rect { x: zona.x + n[0], y: zona.y + n[1], w: n[2], h: n[3] }
    } else {
        zona
    };
    if op.dry_run {
        return Ok(json!({"ok": true, "cmd": "screenshot", "modo": modo, "dry_run": true, "zona": descripcion}).to_string());
    }
    let mut imagen = plataforma::captura_rect(rect).map_err(rechazado)?;
    // Zonas sensibles tapadas en negro.
    for z in &config.ocultar_zonas {
        for y in z.y.max(0)..(z.y + z.h).min(imagen.height() as i32) {
            for x in z.x.max(0)..(z.x + z.w).min(imagen.width() as i32) {
                imagen.put_pixel(x as u32, y as u32, image::Rgba([0, 0, 0, 255]));
            }
        }
    }
    let (orig_w, orig_h) = (imagen.width(), imagen.height());
    let max_ancho = match modo {
        "mini" => config.captura_ancho_mini,
        "full" | "window" | "monitor" => orig_w,
        _ => config.captura_ancho_eco,
    };
    let escala = logica::escala_captura(orig_w, max_ancho);
    let reducida = if escala < 1.0 {
        image::imageops::resize(
            &imagen,
            ((orig_w as f64 * escala) as u32).max(1),
            ((orig_h as f64 * escala) as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        imagen.clone()
    };
    // PNG completo de referencia para el medidor de ahorro.
    let mut png_full: Vec<u8> = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(imagen).write_to(
        &mut std::io::Cursor::new(&mut png_full),
        image::ImageFormat::Png,
    );
    let mut jpeg: Vec<u8> = Vec::new();
    let rgb = image::DynamicImage::ImageRgba8(reducida.clone()).to_rgb8();
    let mut codificador = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, config.captura_calidad_jpeg.min(100) as u8);
    codificador
        .encode_image(&rgb)
        .map_err(|e| rechazado(format!("No se pudo codificar la captura: {e}")))?;
    let hash = logica::hash_bytes(&jpeg);
    if config.captura_sin_cambios && modo != "full" && hash == estado.ultimo_hash {
        registrar(dir, estado, "screenshot", nivel, rect.x, rect.y, &descripcion);
        let datos = json!({"ok": true, "cmd": "screenshot", "sin_cambios": true, "bytes": 0, "ahorro_pct": 100, "gesto": "mirar", "ambito": ambito(estado)});
        return Ok(if op.compact { logica::respuesta_compacta(&datos) } else { datos.to_string() });
    }
    let shots = if config.shots_dir.is_empty() { dir.join("shots") } else { PathBuf::from(&config.shots_dir) };
    std::fs::create_dir_all(&shots).map_err(|e| rechazado(format!("No se pudo crear la carpeta de capturas: {e}")))?;
    let ruta = shots.join("latest.jpg");
    std::fs::write(&ruta, &jpeg).map_err(|e| rechazado(format!("No se pudo guardar la captura: {e}")))?;
    estado.ultimo_hash = hash;
    estado.capturas += 1;
    estado.ahorro_bytes_total += png_full.len().saturating_sub(jpeg.len()) as u64;
    registrar(dir, estado, "screenshot", nivel, rect.x, rect.y, &descripcion);
    let datos = json!({
        "ok": true, "cmd": "screenshot", "ruta": ruta.display().to_string(),
        "w": reducida.width(), "h": reducida.height(), "orig_w": orig_w, "orig_h": orig_h,
        "escala": escala, "bytes": jpeg.len(), "ahorro_pct": logica::ahorro_pct(jpeg.len(), png_full.len()),
        "gesto": "mirar", "ambito": ambito(estado), "admin": estado.admin_activo(ahora_unix()),
    });
    Ok(if op.compact { logica::respuesta_compacta(&datos) } else { serde_json::to_string_pretty(&datos).unwrap_or_default() })
}

fn entero(args: &[String], i: usize) -> Result<i32, Fallo> {
    args.get(i)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| rechazado("Se esperaban coordenadas enteras x y."))
}

fn raton(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, comando: &str, args: &[String]) -> Result<String, Fallo> {
    let nivel = exigir_permiso(dir, config, estado, op, comando, &format!("usar el ratón de la IA ({comando})"))?;
    let (zona, _) = zona_autorizada(config, estado)?;
    let a_pantalla = |x: i32, y: i32, eco: bool| -> (i32, i32) {
        if eco {
            let escala = logica::escala_captura(zona.w as u32, config.captura_ancho_eco);
            let (rx, ry) = logica::coordenada_imagen(x, y, escala);
            (zona.x + rx, zona.y + ry)
        } else {
            (zona.x + x, zona.y + y)
        }
    };
    let dentro = |x: i32, y: i32| -> Result<(), Fallo> {
        if estado.total_activo(ahora_unix()) || zona.contiene(x, y) {
            Ok(())
        } else {
            Err(rechazado("Coordenadas fuera de la zona autorizada: rechazado."))
        }
    };
    match comando {
        "move" | "move-eco" => {
            let (x, y) = a_pantalla(entero(args, 0)?, entero(args, 1)?, comando == "move-eco");
            dentro(x, y)?;
            if !op.dry_run {
                plataforma::mover_mano(x, y).map_err(rechazado)?;
            }
            registrar(dir, estado, comando, nivel, x, y, "moviendo la mano de la IA");
            Ok(json!({"ok": true, "cmd": comando, "x": x, "y": y, "gesto": "abierta"}).to_string())
        }
        "click" | "click-eco" => {
            let (x, y) = a_pantalla(entero(args, 0)?, entero(args, 1)?, comando == "click-eco");
            dentro(x, y)?;
            let boton = args.get(2).map(|s| s.as_str()).unwrap_or("left");
            if !op.dry_run {
                plataforma::clic(x, y, boton, config.restaurar_raton).map_err(rechazado)?;
            }
            registrar(dir, estado, comando, nivel, x, y, "clic de la IA");
            Ok(json!({"ok": true, "cmd": comando, "x": x, "y": y, "boton": boton, "gesto": "pellizco"}).to_string())
        }
        "click-name" => Err(rechazado(
            "click-name necesita el árbol de elementos (UI Automation): «Sin verificar» en esta versión Rust; usa screenshot eco + click-eco.",
        )),
        "drag" => {
            let (x1, y1) = a_pantalla(entero(args, 0)?, entero(args, 1)?, false);
            let (x2, y2) = a_pantalla(entero(args, 2)?, entero(args, 3)?, false);
            dentro(x1, y1)?;
            dentro(x2, y2)?;
            if !op.dry_run {
                plataforma::arrastrar(x1, y1, x2, y2, config.restaurar_raton).map_err(rechazado)?;
            }
            registrar(dir, estado, comando, nivel, x2, y2, "arrastrando");
            Ok(json!({"ok": true, "cmd": "drag", "gesto": "agarrar"}).to_string())
        }
        "scroll" => {
            let pasos: i32 = args.first().and_then(|s| s.parse().ok()).unwrap_or(3);
            let (x, y) = (estado.mano_x, estado.mano_y);
            if !op.dry_run {
                plataforma::rueda(x, y, pasos).map_err(rechazado)?;
            }
            registrar(dir, estado, comando, nivel, x, y, "rueda");
            Ok(json!({"ok": true, "cmd": "scroll", "pasos": pasos, "gesto": "rueda"}).to_string())
        }
        _ => unreachable!(),
    }
}

fn teclado(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, comando: &str, args: &[String]) -> Result<String, Fallo> {
    let texto = args.join(" ");
    if texto.is_empty() {
        return Err(rechazado(format!("{comando} necesita texto o combinación.")));
    }
    if logica::titulo_bloqueado(&estado.ventana_titulo, &config.extra_blocked_titles) && !estado.total_activo(ahora_unix()) {
        return Err(rechazado("Ventana bloqueada por seguridad: no se escribe ahí."));
    }
    if comando == "key" && logica::tecla_bloqueada(&texto) {
        return Err(rechazado(format!("Combinación bloqueada por seguridad: {texto}")));
    }
    let nivel = exigir_permiso(dir, config, estado, op, comando, &format!("escribir con el teclado ({comando})"))?;
    if !op.dry_run {
        match comando {
            "type" => plataforma::teclear(&texto),
            "paste" => plataforma::pegar(&texto),
            _ => plataforma::tecla(&texto),
        }
        .map_err(rechazado)?;
    }
    let (mx,my)=(estado.mano_x,estado.mano_y); registrar(dir, estado, comando, nivel, mx, my, "escribiendo");
    Ok(json!({"ok": true, "cmd": comando, "gesto": "teclado"}).to_string())
}

fn consola(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, comando: &str, args: &[String]) -> Result<String, Fallo> {
    if comando == "console-list" {
        let mut lista = config.consola_permitidos.clone();
        if lista.is_empty() {
            lista = vec!["(lista blanca por defecto de ManoSegura)".into()];
        }
        return Ok(json!({"ok": true, "permitidos": lista, "permitidos_admin": config.consola_permitidos_admin}).to_string());
    }
    let texto = args.join(" ");
    let ahora = ahora_unix();
    let clasificacion = logica::clasificar_consola(
        &texto,
        &config.consola_permitidos,
        &config.consola_permitidos_admin,
        estado.admin_activo(ahora),
        estado.total_activo(ahora),
    );
    if comando == "check-console" {
        let clase = match clasificacion.clase {
            ClaseConsola::Permitido => "PERMITIDO",
            ClaseConsola::Confirmar => "CONFIRMAR",
            ClaseConsola::Bloqueado => "BLOQUEADO",
        };
        return Ok(json!({"ok": true, "cmd": "check-console", "clase": clase, "motivo": clasificacion.motivo, "sudo": clasificacion.sudo}).to_string());
    }
    match clasificacion.clase {
        ClaseConsola::Bloqueado => {
            let _ = auditar(dir, "console", "consola", ambito(estado), estado.admin_activo(ahora), "bloqueado");
            Err(rechazado(clasificacion.motivo.unwrap_or_else(|| "Comando bloqueado.".into())))
        }
        ClaseConsola::Confirmar => {
            // Confirmación expresa acción a acción, nunca por sesión ni lote.
            if op.dry_run {
                return Ok(json!({"ok": true, "cmd": "console", "dry_run": true, "clase": "confirmar"}).to_string());
            }
            if !plataforma::consentimiento(
                "ManoSegura — comando destructivo",
                &format!("La IA quiere ejecutar: {texto}\nEs destructivo. ¿Lo confirmas expresamente?"),
                config.confirm_timeout_sec as u64,
            ) {
                let _ = auditar(dir, "console", "consola", ambito(estado), estado.admin_activo(ahora), "destructivo cancelado");
                return Err(cancelado("Comando destructivo cancelado por el dueño."));
            }
            ejecutar_consola(dir, config, estado, op, &clasificacion.comando, clasificacion.sudo)
        }
        ClaseConsola::Permitido => {
            let nivel = exigir_permiso(dir, config, estado, op, "console", &format!("ejecutar en consola: {texto}"))?;
            let _ = nivel;
            ejecutar_consola(dir, config, estado, op, &clasificacion.comando, clasificacion.sudo)
        }
    }
}

fn ejecutar_consola(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, comando: &str, sudo: bool) -> Result<String, Fallo> {
    if op.dry_run {
        return Ok(json!({"ok": true, "cmd": "console", "dry_run": true, "comando": comando, "sudo": sudo}).to_string());
    }
    let (codigo, salida) = plataforma::ejecutar_consola(comando, sudo, config.consola_timeout_sec as u64, &config.consola_carpeta)
        .map_err(rechazado)?;
    let (mx,my)=(estado.mano_x,estado.mano_y); registrar(dir, estado, "console", Nivel::Consola, mx, my, "consola");
    Ok(json!({"ok": codigo == 0, "cmd": "console", "codigo": codigo, "salida": salida, "gesto": "teclado"}).to_string())
}

fn lote(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, args: &[String]) -> Result<String, Fallo> {
    let ruta = args.first().ok_or_else(|| rechazado("batch necesita la ruta del fichero de pasos JSON."))?;
    let contenido = std::fs::read_to_string(ruta).map_err(|e| rechazado(format!("No se pudo leer el lote: {e}")))?;
    let valor: Value = serde_json::from_str(&contenido).map_err(|e| rechazado(format!("Lote JSON no válido: {e}")))?;
    let pasos: Vec<Paso> = serde_json::from_value(valor.get("steps").cloned().unwrap_or(Value::Null))
        .map_err(|e| rechazado(format!("Lote sin lista «steps» válida: {e}")))?;
    let validado = logica::lote_valido(&pasos);
    if let Some(motivo) = validado.motivo {
        return Err(rechazado(motivo));
    }
    // Un solo consentimiento, el del nivel mayor del lote.
    if let Some(nivel) = validado.nivel_max {
        let comando_nivel = match nivel {
            Nivel::Ver => "screenshot",
            Nivel::Control => "click",
            Nivel::Consola => "console",
        };
        exigir_permiso(dir, config, estado, op, comando_nivel, &format!("ejecutar un lote de {} pasos", pasos.len()))?;
        // La sesión recién concedida cubre el resto del lote.
        if !op.dry_run {
            estado.nivel_sesion = Some(nivel);
            estado.sesion_hasta = ahora_unix() + (config.sesion_minutos.min(config.trust_max_minutes) as f64) * 60.0;
            guardar(dir, estado);
        }
    }
    let mut resultados: Vec<Value> = Vec::new();
    for paso in &pasos {
        // Los destructivos nunca van en lote.
        if paso.cmd == "console" {
            let c = logica::clasificar_consola(
                &paso.args.join(" "),
                &config.consola_permitidos,
                &config.consola_permitidos_admin,
                estado.admin_activo(ahora_unix()),
                estado.total_activo(ahora_unix()),
            );
            if c.clase == ClaseConsola::Confirmar {
                resultados.push(json!({"cmd": "console", "ok": false, "error": "Destructivo en lote: rechazado, pide confirmación expresa fuera del lote."}));
                continue;
            }
        }
        match ejecutar(&paso.cmd.to_lowercase(), &paso.args, op) {
            Ok(salida) => resultados.push(json!({"cmd": paso.cmd, "ok": true, "salida": salida.chars().take(400).collect::<String>()})),
            Err((codigo, mensaje)) => {
                resultados.push(json!({"cmd": paso.cmd, "ok": false, "codigo": codigo, "error": mensaje}));
                break;
            }
        }
        // Recarga estado tras cada paso (focus/monitor lo cambian).
        *estado = Estado::cargar(dir);
    }
    let datos = json!({"ok": true, "cmd": "batch", "n": pasos.len(), "resultados": resultados});
    Ok(if op.compact { logica::respuesta_compacta(&datos) } else { serde_json::to_string_pretty(&datos).unwrap_or_default() })
}

fn modo_dueno(dir: &Path, config: &Config, estado: &mut Estado, op: &Opciones, comando: &str, args: &[String]) -> Result<String, Fallo> {
    let accion = args.first().map(|s| s.as_str()).unwrap_or("status");
    let ahora = ahora_unix();
    match accion {
        "status" => Ok(json!({
            "ok": true, "cmd": comando,
            "total": estado.total_activo(ahora), "admin": estado.admin_activo(ahora),
            "ambito": ambito(estado),
        })
        .to_string()),
        "off" => {
            if comando == "total" {
                estado.total_hasta = 0.0;
            } else {
                estado.admin_hasta = 0.0;
            }
            guardar(dir, estado);
            let _ = auditar(dir, comando, "consola", ambito(estado), estado.admin_activo(ahora), "modo apagado por el dueño");
            Ok(json!({"ok": true, "cmd": comando, "activo": false}).to_string())
        }
        "on" => {
            let minutos: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(if comando == "total" {
                config.total_minutos as f64
            } else {
                config.admin_minutos as f64
            });
            let aviso = if comando == "total" {
                "¿Activar CONTROL TOTAL? La IA podrá trabajar en cualquier ventana y monitor y abrir aplicaciones, con caducidad. La mano con ojos seguirá mostrando dónde actúa y el pánico lo corta."
            } else {
                "¿Activar ADMINISTRADOR? Saldrá el aviso del sistema operativo (UAC en Windows, contraseña polkit/sudo en Linux) y lo aceptas/escribes tú ahí. ManoSegura nunca ve tu contraseña."
            };
            if op.dry_run {
                return Ok(json!({"ok": true, "cmd": comando, "dry_run": true, "activo": false, "aviso": aviso}).to_string());
            }
            if !plataforma::consentimiento("ManoSegura — solo el dueño", aviso, config.confirm_timeout_sec as u64) {
                let _ = auditar(dir, comando, "consola", ambito(estado), false, "activación cancelada");
                return Err(cancelado("Activación cancelada por el dueño."));
            }
            if comando == "admin" {
                plataforma::activar_admin().map_err(rechazado)?;
                estado.admin_hasta = ahora + minutos * 60.0;
            } else {
                estado.total_hasta = ahora + minutos * 60.0;
            }
            guardar(dir, estado);
            let _ = auditar(dir, comando, "consola", ambito(estado), estado.admin_activo(ahora), "modo activado por el dueño");
            Ok(json!({"ok": true, "cmd": comando, "activo": true, "minutos": minutos}).to_string())
        }
        otro => Err(rechazado(format!("{comando}: opción no válida «{otro}» (on [minutos]|off|status)"))),
    }
}

fn ayuda() -> String {
    format!(
        "ManoSegura {VERSION} — una ventana, un monitor, tu permiso, pocos tokens.\n\
Comandos: panel | overlay | monitors | monitor <n|nombre|ventana> | list-windows | focus <titulo|id>\n\
  screenshot [eco|mini|zoom x y w h|full] | tree | move x y | click x y [left|right|double|middle]\n\
  move-eco x y | click-eco x y | drag x1 y1 x2 y2 | scroll [pasos] | type <texto> | paste <texto> | key <combo>\n\
  console \"<comando>\" | check-console \"<comando>\" | console-list | batch <pasos.json> [--compact]\n\
  open <app> (solo control total) | pause | resume | panic | enable | total on|off | admin on|off\n\
  mano on|off|ojos-on|ojos-off|status | status | token-new | vistas [carpeta] | version\n\
Opciones: --dry-run (simula), --compact (JSON de una línea), --token X.
Panel en Español / English / 简体中文 / 日本語: selector en la cabecera,
guardado en config.json como Idioma: es-ES | en | zh-CN | ja.\n\
Salidas: 0 ok, 2 rechazado por seguridad, 3 cancelado por el dueño."
    )
}

struct AppPanel {
    panel: interfaz::Panel,
}

impl eframe::App for AppPanel {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        self.panel.dibujar(ctx);
    }
}

fn abrir_panel() {
    let idioma = Config::cargar(dir_estado().join("config.json")).idioma();
    let opciones = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(idiomas::texto(idioma, "titulo_panel"))
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([880.0, 620.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "ManoSegura",
        opciones,
        Box::new(|cc| {
            interfaz::aplicar_tema(&cc.egui_ctx);
            Ok(Box::new(AppPanel { panel: interfaz::Panel::nuevo() }))
        }),
    );
}

struct AppOverlay {
    estado: Estado,
    pos: eframe::egui::Pos2,
    /// Esquina del monitor de trabajo en el escritorio: la mano se dibuja en
    /// coordenadas locales de la ventana, que cubre solo ese monitor.
    origen: (i32, i32),
    inicio: std::time::Instant,
}

impl eframe::App for AppOverlay {
    fn clear_color(&self, _visuals: &eframe::egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        // Recarga el estado: la mano sigue el punto de acción que escriben
        // los comandos, viajando por la pantalla desde arriba.
        self.estado = Estado::cargar(&dir_estado());
        let punto = eframe::egui::pos2(
            (self.estado.mano_x - self.origen.0) as f32,
            (self.estado.mano_y - self.origen.1) as f32,
        );
        let objetivo = punto - eframe::egui::vec2(0.0, 110.0);
        let antes = self.pos;
        self.pos += (objetivo - self.pos) * 0.18;
        let gesto = Gesto::desde(&self.estado.gesto).unwrap_or(Gesto::Abierta);
        // Los ojos miran a donde va a actuar la IA: mientras viaja, en la
        // dirección del movimiento; quieta, al punto de acción (debajo).
        let movimiento = self.pos - antes;
        let mirada = if movimiento.length() > 1.5 {
            movimiento.normalized()
        } else {
            let hacia = punto - self.pos;
            if hacia.length() > 0.5 { hacia.normalized() } else { eframe::egui::vec2(0.0, 1.0) }
        };
        eframe::egui::CentralPanel::default()
            .frame(eframe::egui::Frame::none())
            .show(ctx, |ui| {
                if self.estado.mano_activa && !self.estado.desactivada {
                    mano::dibujar_mano(
                        ui.painter(),
                        self.pos,
                        84.0,
                        gesto,
                        0.95,
                        self.inicio.elapsed().as_secs_f64(),
                        mirada,
                    );
                }
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn abrir_overlay() {
    // Ventana transparente, siempre encima y que deja pasar los clics:
    // la mano es el ratón de la IA y nunca interfiere con el tuyo. Cubre el
    // monitor de trabajo (el elegido con `monitor <n>` o `TargetMonitor`).
    let config = Config::cargar(dir_estado().join("config.json"));
    let estado = Estado::cargar(&dir_estado());
    let idioma = config.idioma();
    let (origen, tamano) = match plataforma::monitores() {
        Ok(m) if !m.is_empty() => {
            let por_defecto = logica::resolver_monitor(&config.target_monitor, &m).unwrap_or(0);
            let i = estado.monitor.unwrap_or(por_defecto).min(m.len() - 1);
            let b = m[i].bounds;
            ((b.x, b.y), (b.w.max(1) as f32, b.h.max(1) as f32))
        }
        _ => ((0, 0), (1920.0, 1080.0)),
    };
    let opciones = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(idiomas::texto(idioma, "titulo_overlay"))
            // En Hyprland, clase fija para reglas: float, pin, sin foco.
            .with_app_id("manosegura-mano")
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_mouse_passthrough(true)
            .with_position([origen.0 as f32, origen.1 as f32])
            .with_inner_size([tamano.0, tamano.1]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "ManoSegura overlay",
        opciones,
        Box::new(move |_cc| {
            Ok(Box::new(AppOverlay {
                estado,
                pos: eframe::egui::pos2(tamano.0 / 2.0, tamano.1 / 3.0),
                origen,
                inicio: std::time::Instant::now(),
            }))
        }),
    );
}

fn generar_vistas(carpeta: &str) -> Result<String, Fallo> {
    let ctx = eframe::egui::Context::default();
    interfaz::aplicar_tema(&ctx);
    let mut raster = vistas::Rasterizador::default();
    let base = PathBuf::from(carpeta);
    let mut panel = interfaz::Panel::nuevo();
    let idioma = panel.idioma;
    raster
        .guardar_vista(&ctx, &base.join("panel-manosegura.jpg"), |c| panel.dibujar(c))
        .map_err(rechazado)?;
    // El mismo panel en chino simplificado y japonés, para verificar que
    // «简体中文» y «日本語» se renderizan con la fuente CJK del sistema
    // (sin tocar la config del dueño: `con_idioma` solo fuerza la vista).
    for (idioma_vista, fichero) in [
        (idiomas::Idioma::Zh, "panel-manosegura-zh.jpg"),
        (idiomas::Idioma::Ja, "panel-manosegura-ja.jpg"),
    ] {
        vistas::guardar_vista_panel_idioma(&mut raster, &ctx, &base.join(fichero), idioma_vista)
            .map_err(rechazado)?;
    }
    raster
        .guardar_vista(&ctx, &base.join("mano-gestos.jpg"), |c| {
            interfaz::dibujar_escena_gestos(c, idioma)
        })
        .map_err(rechazado)?;
    raster
        .guardar_vista(&ctx, &base.join("portada-readme.jpg"), |c| {
            interfaz::dibujar_portada(c, idioma)
        })
        .map_err(rechazado)?;
    Ok(json!({"ok": true, "cmd": "vistas", "carpeta": carpeta, "ficheros": ["panel-manosegura.jpg", "panel-manosegura-zh.jpg", "panel-manosegura-ja.jpg", "mano-gestos.jpg", "portada-readme.jpg"]}).to_string())
}
