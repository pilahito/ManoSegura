//! Plataforma Linux de ManoSegura 3.0, todo en Rust.
//!
//! Invoca herramientas del sistema con argumentos fijos y sin shell:
//! `hyprctl`/`grim`/`ydotool` en Hyprland/Wayland, `xdotool`/`maim`/`xrandr`
//! en X11, `zenity`/`kdialog` para el consentimiento y `pkexec`/`sudo` para
//! administrador. Nunca instala nada: si falta una herramienta, el error
//! dice qué instalar en Arch/CachyOS y en Debian/Ubuntu.
//!
//! Límites honestos:
//! - En Wayland genérico (sin Hyprland) listar ventanas no es fiable sin el
//!   compositor: se devuelve error, no una lista inventada.
//! - En Wayland el clic va por `ydotool` (dispositivo virtual uinput) y el
//!   compositor no expone la posición del cursor del usuario, así que la
//!   restauración de su ratón tras el clic no está garantizada (en X11 sí).
//! - La contraseña solo se escribe en el aviso del sistema (`pkexec`/polkit
//!   o `sudo` en terminal): aquí nunca se lee, se guarda ni se pasa.
//! - «Sin verificar en Hyprland real» hasta probarlo en TitanOS.

use super::VentanaInfo;
use crate::logica::{Gesto, MonitorInfo, Rect};
use std::io::{IsTerminal, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- entorno

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Entorno {
    Hyprland,
    Wayland,
    X11,
    SinEscritorio,
}

impl Entorno {
    fn nombre(self) -> &'static str {
        match self {
            Entorno::Hyprland => "Hyprland",
            Entorno::Wayland => "Wayland",
            Entorno::X11 => "X11",
            Entorno::SinEscritorio => "sin escritorio gráfico",
        }
    }
    fn es_wayland(self) -> bool {
        matches!(self, Entorno::Hyprland | Entorno::Wayland)
    }
}

fn entorno() -> Entorno {
    let presente = |k: &str| std::env::var_os(k).map(|v| !v.is_empty()).unwrap_or(false);
    if presente("HYPRLAND_INSTANCE_SIGNATURE") {
        Entorno::Hyprland
    } else if presente("WAYLAND_DISPLAY") {
        Entorno::Wayland
    } else if presente("DISPLAY") {
        Entorno::X11
    } else {
        Entorno::SinEscritorio
    }
}

pub fn nombre_sistema() -> &'static str {
    "linux"
}

// ------------------------------------------------------- procesos externos

/// Busca un ejecutable en el PATH (sin shell).
fn which(nombre: &str) -> Option<PathBuf> {
    if nombre.contains('/') {
        let p = PathBuf::from(nombre);
        return es_ejecutable(&p).then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidato = dir.join(nombre);
        if es_ejecutable(&candidato) {
            return Some(candidato);
        }
    }
    None
}

fn es_ejecutable(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// Comando de instalación sugerido (Arch/CachyOS, Debian/Ubuntu).
fn instalar(herramienta: &str) -> (&'static str, &'static str) {
    match herramienta {
        "grim" => ("sudo pacman -S grim", "sudo apt install grim"),
        "ydotool" => (
            "sudo pacman -S ydotool (y activa el daemon: systemctl --user enable --now ydotool)",
            "sudo apt install ydotool (y activa el daemon ydotoold)",
        ),
        "hyprctl" => ("viene con Hyprland (sudo pacman -S hyprland)", "no aplica fuera de Hyprland"),
        "wlr-randr" => ("sudo pacman -S wlr-randr", "sudo apt install wlr-randr"),
        "xdotool" => ("sudo pacman -S xdotool", "sudo apt install xdotool"),
        "maim" => ("sudo pacman -S maim", "sudo apt install maim"),
        "xrandr" => ("sudo pacman -S xorg-xrandr", "sudo apt install x11-xserver-utils"),
        "zenity" => ("sudo pacman -S zenity", "sudo apt install zenity"),
        "kdialog" => ("sudo pacman -S kdialog", "sudo apt install kdialog"),
        "wl-copy" => ("sudo pacman -S wl-clipboard", "sudo apt install wl-clipboard"),
        "xclip" => ("sudo pacman -S xclip", "sudo apt install xclip"),
        "pkexec" => (
            "sudo pacman -S polkit (y tu agente polkit, p. ej. hyprpolkitagent)",
            "sudo apt install policykit-1",
        ),
        "sudo" => ("sudo pacman -S sudo", "sudo apt install sudo"),
        _ => ("", ""),
    }
}

fn mensaje_falta(herramienta: &str, para: &str) -> String {
    let (arch, deb) = instalar(herramienta);
    format!(
        "Falta «{herramienta}» para {para}. Instálalo tú: Arch/CachyOS: {arch} | \
         Debian/Ubuntu: {deb}. ManoSegura nunca instala nada automáticamente."
    )
}

fn exigir(herramienta: &str, para: &str) -> Result<PathBuf, String> {
    which(herramienta).ok_or_else(|| mensaje_falta(herramienta, para))
}

struct Salida {
    codigo: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    timeout: bool,
}

impl Salida {
    fn texto(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
    fn error_texto(&self) -> String {
        let e = String::from_utf8_lossy(&self.stderr);
        let e = e.trim();
        if e.is_empty() {
            String::from_utf8_lossy(&self.stdout).trim().to_string()
        } else {
            e.to_string()
        }
    }
}

fn recortar(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let corte: String = s.chars().take(max).collect();
        format!("{corte}…")
    }
}

/// Mata el proceso (y su grupo, si se creó uno) sin shell.
fn matar(child: &mut Child, grupo: bool) {
    if grupo {
        // `kill` con argumentos fijos sobre el grupo creado para la consola:
        // así también mueren los hijos que haya lanzado el comando.
        let pgid = format!("-{}", child.id());
        let _ = Command::new("kill")
            .args(["-s", "KILL", "--", &pgid])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// Ejecuta un comando ya construido, capturando salida, con timeout real
/// (al vencer, mata el proceso). Sin shell: los argumentos van tal cual.
fn correr_cmd(
    mut cmd: Command,
    timeout: Duration,
    entrada: Option<&[u8]>,
    grupo_propio: bool,
) -> Result<Salida, String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if entrada.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    if grupo_propio {
        cmd.process_group(0);
    }
    let programa = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar «{programa}»: {e}"))?;

    // Lectores en hilos para no bloquearnos si el proceso llena un pipe.
    let leer = |pipe: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        if let Some(mut p) = pipe {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = p.read_to_end(&mut buf);
                let _ = tx.send(buf);
            });
        } else {
            let _ = tx.send(Vec::new());
        }
        rx
    };
    let rx_out = leer(child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let rx_err = leer(child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));

    if let Some(datos) = entrada {
        if let Some(mut stdin) = child.stdin.take() {
            let datos = datos.to_vec();
            std::thread::spawn(move || {
                let _ = stdin.write_all(&datos);
            });
        }
    }

    let limite = Instant::now() + timeout;
    let (codigo, timeout_vencido) = loop {
        match child.try_wait() {
            Ok(Some(estado)) => break (estado.code(), false),
            Ok(None) => {
                if Instant::now() >= limite {
                    matar(&mut child, grupo_propio);
                    let estado = child.wait().ok();
                    break (estado.and_then(|e| e.code()), true);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("Error esperando a «{programa}»: {e}")),
        }
    };
    // Si un nieto heredó los pipes, no esperamos para siempre.
    let stdout = rx_out.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    let stderr = rx_err.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    Ok(Salida {
        codigo,
        stdout,
        stderr,
        timeout: timeout_vencido,
    })
}

/// Ejecuta `argv` (sin shell) y devuelve su salida aunque falle.
/// Socket del daemon ydotoold. Si `YDOTOOL_SOCKET` ya está puesto se
/// respeta; si no, se usa `$XDG_RUNTIME_DIR/.ydotool_socket` cuando existe
/// (es donde lo crea el servicio de usuario `ydotool.service`). Sin esto,
/// el cliente puede buscar otro socket y no llegar al daemon.
fn socket_ydotool() -> Option<String> {
    if std::env::var_os("YDOTOOL_SOCKET").is_some() {
        return None;
    }
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    let ruta = std::path::Path::new(&dir).join(".ydotool_socket");
    if ruta.exists() {
        Some(ruta.to_string_lossy().into_owned())
    } else {
        None
    }
}

fn correr(argv: &[&str], timeout_s: u64) -> Result<Salida, String> {
    let mut cmd = Command::new(argv[0]);
    cmd.args(&argv[1..]);
    if argv[0] == "ydotool" {
        if let Some(socket) = socket_ydotool() {
            cmd.env("YDOTOOL_SOCKET", socket);
        }
    }
    correr_cmd(cmd, Duration::from_secs(timeout_s.max(1)), None, false)
}

/// Como `correr`, pero exige código 0; si no, error en español con el
/// stderr de la herramienta recortado.
fn correr_ok(argv: &[&str], timeout_s: u64, que: &str) -> Result<Salida, String> {
    let salida = correr(argv, timeout_s)?;
    if salida.timeout {
        return Err(format!(
            "{que}: «{}» superó {timeout_s} s y fue detenido.",
            argv[0]
        ));
    }
    if salida.codigo != Some(0) {
        let detalle = recortar(&salida.error_texto(), 300);
        return Err(format!(
            "{que}: «{}» falló (código {}).{}",
            argv[0],
            salida.codigo.map(|c| c.to_string()).unwrap_or_else(|| "señal".into()),
            if detalle.is_empty() {
                String::new()
            } else {
                format!(" Detalle: {detalle}")
            }
        ));
    }
    Ok(salida)
}

// ------------------------------------------------------------ monitores

fn json_i32(v: &serde_json::Value, clave: &str) -> Option<i32> {
    v.get(clave).and_then(|x| x.as_i64()).map(|n| n as i32)
}
fn json_str(v: &serde_json::Value, clave: &str) -> String {
    v.get(clave)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

/// Monitores según Hyprland, con su id interno (para mapear ventanas).
fn monitores_hypr() -> Result<Vec<(i64, MonitorInfo)>, String> {
    exigir("hyprctl", "listar monitores en Hyprland")?;
    let salida = correr_ok(&["hyprctl", "monitors", "-j"], 10, "Listar monitores")?;
    let datos: serde_json::Value = serde_json::from_str(&salida.texto())
        .map_err(|e| format!("hyprctl devolvió un JSON no válido: {e}"))?;
    let lista = datos
        .as_array()
        .ok_or("hyprctl no devolvió una lista de monitores (Sin lectura).")?;
    let mut out = Vec::new();
    for m in lista {
        let escala = m.get("scale").and_then(|s| s.as_f64()).filter(|s| *s > 0.0).unwrap_or(1.0);
        let (mut w, mut h) = (
            json_i32(m, "width").unwrap_or(0) as f64,
            json_i32(m, "height").unwrap_or(0) as f64,
        );
        // Transformaciones impares = monitor girado 90°/270°: se cruzan w/h.
        if json_i32(m, "transform").unwrap_or(0) % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        out.push((
            m.get("id").and_then(|i| i.as_i64()).unwrap_or(-1),
            MonitorInfo {
                nombre: json_str(m, "name"),
                id: json_str(m, "description"),
                bounds: Rect {
                    x: json_i32(m, "x").unwrap_or(0),
                    y: json_i32(m, "y").unwrap_or(0),
                    w: (w / escala).round() as i32,
                    h: (h / escala).round() as i32,
                },
                primario: m.get("focused").and_then(|f| f.as_bool()).unwrap_or(false),
            },
        ));
    }
    if out.is_empty() {
        return Err("Hyprland no reporta monitores (Sin lectura).".into());
    }
    if !out.iter().any(|(_, m)| m.primario) {
        out[0].1.primario = true;
    }
    Ok(out)
}

fn monitores_wlr() -> Result<Vec<MonitorInfo>, String> {
    exigir("wlr-randr", "listar monitores en Wayland (o usa Hyprland/hyprctl)")?;
    let salida = correr_ok(&["wlr-randr", "--json"], 10, "Listar monitores")?;
    let datos: serde_json::Value = serde_json::from_str(&salida.texto())
        .map_err(|e| format!("wlr-randr devolvió un JSON no válido: {e}"))?;
    let lista = datos
        .as_array()
        .ok_or("wlr-randr no devolvió una lista de monitores (Sin lectura).")?;
    let mut out = Vec::new();
    for m in lista {
        if !m.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true) {
            continue;
        }
        let modos = m.get("modes").and_then(|x| x.as_array());
        let modo = modos.and_then(|ms| {
            ms.iter()
                .find(|mo| mo.get("current").and_then(|c| c.as_bool()).unwrap_or(false))
                .or_else(|| ms.first())
        });
        let escala = m.get("scale").and_then(|s| s.as_f64()).filter(|s| *s > 0.0).unwrap_or(1.0);
        let pos = m.get("position");
        out.push(MonitorInfo {
            nombre: json_str(m, "name"),
            id: json_str(m, "description"),
            bounds: Rect {
                x: pos.and_then(|p| json_i32(p, "x")).unwrap_or(0),
                y: pos.and_then(|p| json_i32(p, "y")).unwrap_or(0),
                w: (modo.and_then(|mo| json_i32(mo, "width")).unwrap_or(0) as f64 / escala).round() as i32,
                h: (modo.and_then(|mo| json_i32(mo, "height")).unwrap_or(0) as f64 / escala).round() as i32,
            },
            primario: out.is_empty(),
        });
    }
    if out.is_empty() {
        return Err("wlr-randr no reporta monitores activos (Sin lectura).".into());
    }
    Ok(out)
}

fn monitores_x11() -> Result<Vec<MonitorInfo>, String> {
    exigir("xrandr", "listar monitores en X11")?;
    let salida = correr_ok(&["xrandr", "--query"], 10, "Listar monitores")?;
    let mut out = Vec::new();
    for linea in salida.texto().lines() {
        // «DP-1 connected primary 1920x1080+0+0 (normal ...) 527mm x 296mm»
        let mut partes = linea.split_whitespace();
        let nombre = match partes.next() {
            Some(n) => n.to_string(),
            None => continue,
        };
        if partes.next() != Some("connected") {
            continue;
        }
        let resto: Vec<&str> = partes.collect();
        let primario = resto.iter().any(|p| *p == "primary");
        let geo = resto.iter().find(|p| {
            let p = **p;
            p.contains('x') && p.matches('+').count() >= 2
                && p.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
        });
        let geo = match geo {
            Some(g) => *g,
            None => continue, // conectado pero sin modo activo
        };
        // 1920x1080+1920+0  (los desplazamientos pueden ser negativos: +-1920)
        let (tam, pos) = match geo.split_once('+') {
            Some((t, p)) => (t, p),
            None => continue,
        };
        let (w, h) = match tam.split_once('x') {
            Some((w, h)) => (w.parse::<i32>().unwrap_or(0), h.parse::<i32>().unwrap_or(0)),
            None => continue,
        };
        let mut coords = pos.split('+');
        let x = coords.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = coords.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        if w > 0 && h > 0 {
            out.push(MonitorInfo {
                nombre,
                id: String::new(),
                bounds: Rect { x, y, w, h },
                primario,
            });
        }
    }
    if out.is_empty() {
        return Err("xrandr no reporta monitores activos (Sin lectura).".into());
    }
    if !out.iter().any(|m| m.primario) {
        out[0].primario = true;
    }
    Ok(out)
}

pub fn monitores() -> Result<Vec<MonitorInfo>, String> {
    match entorno() {
        Entorno::Hyprland => match monitores_hypr() {
            Ok(lista) => Ok(lista.into_iter().map(|(_, m)| m).collect()),
            Err(e_hypr) => monitores_wlr().map_err(|e_wlr| {
                format!("No puedo listar monitores. hyprctl: {e_hypr} wlr-randr: {e_wlr}")
            }),
        },
        Entorno::Wayland => monitores_wlr(),
        Entorno::X11 => monitores_x11(),
        Entorno::SinEscritorio => Err(
            "No puedo listar monitores: no hay escritorio gráfico en este entorno \
             (sin HYPRLAND_INSTANCE_SIGNATURE, WAYLAND_DISPLAY ni DISPLAY). «Sin lectura»."
                .into(),
        ),
    }
}

fn monitor_de_punto(x: i32, y: i32, mons: &[MonitorInfo]) -> Option<usize> {
    mons.iter().position(|m| {
        x >= m.bounds.x && x < m.bounds.x + m.bounds.w && y >= m.bounds.y && y < m.bounds.y + m.bounds.h
    })
}

// ------------------------------------------------------------- ventanas

pub fn ventanas() -> Result<Vec<VentanaInfo>, String> {
    match entorno() {
        Entorno::Hyprland => {
            exigir("hyprctl", "listar ventanas en Hyprland")?;
            let salida = correr_ok(&["hyprctl", "clients", "-j"], 10, "Listar ventanas")?;
            let datos: serde_json::Value = serde_json::from_str(&salida.texto())
                .map_err(|e| format!("hyprctl devolvió un JSON no válido: {e}"))?;
            let lista = datos
                .as_array()
                .ok_or("hyprctl no devolvió una lista de ventanas (Sin lectura).")?;
            // id interno de monitor de Hyprland -> índice en monitores()
            let ids_monitor: Vec<i64> = monitores_hypr()
                .map(|ms| ms.into_iter().map(|(id, _)| id).collect())
                .unwrap_or_default();
            let mut out = Vec::new();
            for c in lista {
                if !c.get("mapped").and_then(|m| m.as_bool()).unwrap_or(true) {
                    continue;
                }
                if c.get("hidden").and_then(|m| m.as_bool()).unwrap_or(false) {
                    continue;
                }
                let en = c.get("at").and_then(|a| a.as_array());
                let tam = c.get("size").and_then(|a| a.as_array());
                let entero = |a: Option<&Vec<serde_json::Value>>, i: usize| {
                    a.and_then(|v| v.get(i)).and_then(|v| v.as_i64()).unwrap_or(0) as i32
                };
                let rect = Rect {
                    x: entero(en, 0),
                    y: entero(en, 1),
                    w: entero(tam, 0),
                    h: entero(tam, 1),
                };
                if rect.w <= 0 || rect.h <= 0 {
                    continue;
                }
                let monitor_id = c.get("monitor").and_then(|m| m.as_i64()).unwrap_or(-1);
                out.push(VentanaInfo {
                    id: json_str(c, "address"),
                    titulo: json_str(c, "title"),
                    rect,
                    monitor: ids_monitor.iter().position(|id| *id == monitor_id),
                });
            }
            Ok(out)
        }
        Entorno::X11 => {
            exigir("xdotool", "listar ventanas en X11")?;
            let salida = correr(&["xdotool", "search", "--onlyvisible", "--name", ".*"], 15)?;
            if salida.timeout {
                return Err("Listar ventanas: xdotool superó 15 s y fue detenido.".into());
            }
            // xdotool devuelve 1 si no hay coincidencias: eso es lista vacía.
            let mons = monitores().unwrap_or_default();
            let mut out = Vec::new();
            for wid in salida.texto().split_whitespace() {
                if !wid.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let titulo = correr(&["xdotool", "getwindowname", wid], 5)
                    .map(|s| s.texto().trim().to_string())
                    .unwrap_or_default();
                if titulo.is_empty() {
                    continue;
                }
                let geo = correr(&["xdotool", "getwindowgeometry", "--shell", wid], 5)
                    .map(|s| s.texto())
                    .unwrap_or_default();
                let valor = |clave: &str| -> i32 {
                    geo.lines()
                        .find_map(|l| l.strip_prefix(&format!("{clave}=")))
                        .and_then(|v| v.trim().parse::<i32>().ok())
                        .unwrap_or(0)
                };
                let rect = Rect {
                    x: valor("X"),
                    y: valor("Y"),
                    w: valor("WIDTH"),
                    h: valor("HEIGHT"),
                };
                if rect.w <= 0 || rect.h <= 0 {
                    continue;
                }
                let monitor = monitor_de_punto(rect.x + rect.w / 2, rect.y + rect.h / 2, &mons);
                out.push(VentanaInfo {
                    id: wid.to_string(),
                    titulo,
                    rect,
                    monitor,
                });
            }
            Ok(out)
        }
        Entorno::Wayland => Err(
            "Listar ventanas en Wayland genérico no es fiable sin el compositor: \
             no disponible en este entorno. En TitanOS/Hyprland se usa hyprctl; \
             en X11, xdotool. Sin fingir una lista."
                .into(),
        ),
        Entorno::SinEscritorio => Err(
            "Listar ventanas: no hay escritorio gráfico en este entorno. «Sin lectura».".into(),
        ),
    }
}

pub fn enfocar(ventana: &VentanaInfo) -> Result<(), String> {
    let id = ventana.id.trim();
    if id.is_empty() {
        return Err("Enfocar: la ventana no tiene identificador (¿viene de ventanas()?).".into());
    }
    match entorno() {
        Entorno::Hyprland => {
            exigir("hyprctl", "enfocar una ventana en Hyprland")?;
            let direccion = id.strip_prefix("address:").unwrap_or(id);
            if !direccion
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == 'x' || c == 'X')
            {
                return Err(format!(
                    "Enfocar: identificador de ventana Hyprland no válido: «{id}»."
                ));
            }
            let destino = format!("address:{direccion}");
            // Hyprland con configuración clásica acepta `dispatch focuswindow`;
            // con configuración Lua (0.5x) `hyprctl dispatch` interpreta Lua
            // y hay que usar `hl.dsp.focus({ window = ... })`. Se prueba la
            // clásica y, si falla, la Lua (la dirección ya está validada como
            // hexadecimal, así que no puede inyectar código).
            match correr_ok(
                &["hyprctl", "dispatch", "focuswindow", &destino],
                10,
                "Enfocar la ventana",
            ) {
                Ok(_) => Ok(()),
                Err(clasica) => {
                    let lua = format!("hl.dsp.focus({{ window = \"{destino}\" }})");
                    correr_ok(&["hyprctl", "dispatch", &lua], 10, "Enfocar la ventana (Lua)")
                        .map(|_| ())
                        .map_err(|e| format!("{clasica} / {e}"))
                }
            }
        }
        Entorno::X11 => {
            exigir("xdotool", "enfocar una ventana en X11")?;
            if !id.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!(
                    "Enfocar: identificador de ventana X11 no válido: «{id}»."
                ));
            }
            correr_ok(
                &["xdotool", "windowactivate", "--sync", id],
                10,
                "Enfocar la ventana",
            )?;
            Ok(())
        }
        otro => Err(format!(
            "Enfocar una ventana: no disponible en este entorno ({}).",
            otro.nombre()
        )),
    }
}

// -------------------------------------------------------------- captura

static CONTADOR_CAPTURA: AtomicU64 = AtomicU64::new(0);

/// Captura esa zona de pantalla. En Wayland/Hyprland con `grim -g`, en X11
/// con `maim -g`. Con escala del compositor distinta de 1 la imagen puede
/// venir a otro tamaño que `rect`: se devuelve tal cual se capturó.
pub fn captura_rect(rect: Rect) -> Result<image::RgbaImage, String> {
    if rect.w <= 0 || rect.h <= 0 || rect.w > 16384 || rect.h > 16384 {
        return Err(format!(
            "Captura: tamaño no válido {}x{} (debe ser entre 1 y 16384 por lado).",
            rect.w, rect.h
        ));
    }
    let n = CONTADOR_CAPTURA.fetch_add(1, Ordering::Relaxed);
    let ruta = std::env::temp_dir().join(format!(
        "manosegura-captura-{}-{}.png",
        std::process::id(),
        n
    ));
    let ruta_txt = ruta.to_string_lossy().into_owned();
    let resultado = (|| -> Result<image::RgbaImage, String> {
        match entorno() {
            Entorno::Hyprland | Entorno::Wayland => {
                exigir("grim", "capturar la pantalla en Wayland")?;
                let geo = format!("{},{} {}x{}", rect.x, rect.y, rect.w, rect.h);
                correr_ok(&["grim", "-g", &geo, "-t", "png", &ruta_txt], 20, "Capturar la pantalla")?;
            }
            Entorno::X11 => {
                exigir("maim", "capturar la pantalla en X11")?;
                let geo = format!("{}x{}+{}+{}", rect.w, rect.h, rect.x, rect.y);
                correr_ok(&["maim", "-g", &geo, &ruta_txt], 20, "Capturar la pantalla")?;
            }
            Entorno::SinEscritorio => {
                return Err(
                    "Capturar la pantalla: no hay escritorio gráfico en este entorno. «Sin lectura»."
                        .into(),
                )
            }
        }
        let bytes = std::fs::read(&ruta)
            .map_err(|e| format!("Captura: no se pudo leer la imagen capturada: {e}"))?;
        if bytes.is_empty() {
            return Err("Captura: la herramienta devolvió una imagen vacía (Sin lectura).".into());
        }
        let imagen = image::load_from_memory(&bytes)
            .map_err(|e| format!("Captura: imagen no válida: {e}"))?;
        Ok(imagen.to_rgba8())
    })();
    let _ = std::fs::remove_file(&ruta);
    resultado
}

// ------------------------------------------------- mano de la IA (lógica)

/// Posición lógica de la mano guante con ojos. No hay overlay propio en
/// Linux en esta versión: el panel egui dibuja la mano a partir del estado;
/// aquí solo se guarda la última posición/gesto pedidos.
static MANO: Mutex<(i32, i32, bool)> = Mutex::new((0, 0, false));

/// Solo actualiza la posición lógica de la mano de la IA.
/// NO mueve el ratón real del usuario.
pub fn mover_mano(x: i32, y: i32) -> Result<(), String> {
    if let Ok(mut mano) = MANO.lock() {
        *mano = (x, y, true);
    }
    Ok(())
}

/// Anota la posición lógica pedida y, si la mano es visible, se asegura de
/// que la ventana `manosegura overlay` (egui transparente, sin clics) esté
/// abierta: ella lee el estado y dibuja la mano guante con ojos.
pub fn overlay_mano(_gesto: Gesto, x: i32, y: i32, visible: bool) {
    if let Ok(mut mano) = MANO.lock() {
        *mano = (x, y, visible);
    }
    if visible {
        asegurar_overlay();
    }
}

/// Arranca `manosegura overlay` (la mano guante con ojos que sigue a la IA)
/// si aún no está abierto, para que cada acción de ratón se vea en pantalla.
/// Se comprueba con `pgrep`; si no hay `pgrep` o falla, no se arranca nada.
fn asegurar_overlay() {
    if entorno() == Entorno::SinEscritorio || which("pgrep").is_none() {
        return;
    }
    let ya = Command::new("pgrep")
        .args(["-f", "manosegura overlay"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(true);
    if ya {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe)
            .arg("overlay")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

// ------------------------------------------------------- ratón y teclado

fn pista_ydotool() -> &'static str {
    " Revisa que el daemon ydotoold esté activo (systemctl --user enable --now ydotool) \
     y que tu usuario pueda usar /dev/uinput (regla udev de ejemplo incluida). \
     Si los clics caen al doble de distancia, quita la aceleración al ratón \
     virtual de ydotool (en Hyprland: accel_profile flat para \
     ydotoold-virtual-device)."
}

/// Ejecuta ydotool con error honesto si el daemon/uinput falla.
fn ydotool(args: &[&str], que: &str) -> Result<(), String> {
    exigir("ydotool", que)?;
    let mut argv: Vec<&str> = vec!["ydotool"];
    argv.extend_from_slice(args);
    correr_ok(&argv, 15, que).map_err(|e| format!("{e}{}", pista_ydotool()))?;
    Ok(())
}

fn xdotool(args: &[&str], que: &str) -> Result<(), String> {
    exigir("xdotool", que)?;
    let mut argv: Vec<&str> = vec!["xdotool"];
    argv.extend_from_slice(args);
    correr_ok(&argv, 15, que)?;
    Ok(())
}

/// Posición del cursor real del usuario. Solo X11 la expone; en Wayland
/// devuelve `None` (límite honesto: no se puede restaurar lo que no se ve).
fn cursor_real() -> Option<(i32, i32)> {
    if entorno() != Entorno::X11 || which("xdotool").is_none() {
        return None;
    }
    let salida = correr(&["xdotool", "getmouselocation", "--shell"], 5).ok()?;
    let texto = salida.texto();
    let valor = |clave: &str| -> Option<i32> {
        texto
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{clave}=")))
            .and_then(|v| v.trim().parse::<i32>().ok())
    };
    Some((valor("X")?, valor("Y")?))
}

fn restaurar_cursor(antes: Option<(i32, i32)>, restaurar: bool) -> Result<(), String> {
    if !restaurar {
        return Ok(());
    }
    match antes {
        Some((x, y)) => xdotool(
            &["mousemove", "--sync", &x.to_string(), &y.to_string()],
            "restaurar tu ratón a su sitio",
        ),
        // Wayland: no hay posición que restaurar; documentado, no fingido.
        None => Ok(()),
    }
}

/// Combina el resultado de la acción con el intento de restauración.
fn con_restauracion(
    resultado: Result<(), String>,
    antes: Option<(i32, i32)>,
    restaurar: bool,
) -> Result<(), String> {
    let restauracion = restaurar_cursor(antes, restaurar);
    match (resultado, restauracion) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(e)) => Err(format!(
            "La acción se hizo, pero no pude devolver tu ratón a su sitio: {e}"
        )),
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(e2)) => Err(format!("{e} Además, no pude restaurar tu ratón: {e2}")),
    }
}

/// Mueve el cursor del sistema (solo para el instante del clic/arrastre).
fn mover_cursor_sistema(x: i32, y: i32) -> Result<(), String> {
    match entorno() {
        Entorno::Hyprland | Entorno::Wayland => ydotool(
            &[
                "mousemove",
                "--absolute",
                "-x",
                &x.to_string(),
                "-y",
                &y.to_string(),
            ],
            "mover el cursor virtual en Wayland (daemon ydotoold + /dev/uinput)",
        ),
        Entorno::X11 => xdotool(
            &["mousemove", "--sync", &x.to_string(), &y.to_string()],
            "mover el ratón en X11",
        ),
        Entorno::SinEscritorio => Err(
            "Ratón: no hay escritorio gráfico en este entorno. «Sin verificar».".into(),
        ),
    }
}

pub fn clic(x: i32, y: i32, boton: &str, restaurar: bool) -> Result<(), String> {
    let boton = boton.to_lowercase();
    if !matches!(boton.as_str(), "left" | "right" | "double" | "middle") {
        return Err(format!(
            "Clic: botón no válido «{boton}» (usa left, right, double o middle)."
        ));
    }
    let antes = if restaurar { cursor_real() } else { None };
    let accion = (|| -> Result<(), String> {
        mover_cursor_sistema(x, y)?;
        std::thread::sleep(Duration::from_millis(30));
        match entorno() {
            Entorno::Hyprland | Entorno::Wayland => {
                // Códigos ydotool: 0xC0 izquierdo, 0xC1 derecho, 0xC2 central.
                let codigo = match boton.as_str() {
                    "right" => "0xC1",
                    "middle" => "0xC2",
                    _ => "0xC0",
                };
                ydotool(&["click", codigo], "hacer clic en Wayland")?;
                if boton == "double" {
                    std::thread::sleep(Duration::from_millis(80));
                    ydotool(&["click", "0xC0"], "hacer doble clic en Wayland")?;
                }
                Ok(())
            }
            Entorno::X11 => {
                let n = match boton.as_str() {
                    "middle" => "2",
                    "right" => "3",
                    _ => "1",
                };
                let repeticiones = if boton == "double" { "2" } else { "1" };
                xdotool(
                    &["click", "--repeat", repeticiones, n],
                    "hacer clic en X11",
                )
            }
            Entorno::SinEscritorio => Err(
                "Clic: no hay escritorio gráfico en este entorno. «Sin verificar».".into(),
            ),
        }
    })();
    con_restauracion(accion, antes, restaurar)
}

pub fn arrastrar(x1: i32, y1: i32, x2: i32, y2: i32, restaurar: bool) -> Result<(), String> {
    let antes = if restaurar { cursor_real() } else { None };
    let accion = (|| -> Result<(), String> {
        mover_cursor_sistema(x1, y1)?;
        std::thread::sleep(Duration::from_millis(60));
        // Pulsar: ydotool 0x40 = izquierdo abajo; xdotool mousedown 1.
        match entorno() {
            Entorno::Hyprland | Entorno::Wayland => {
                ydotool(&["click", "0x40"], "pulsar el botón para arrastrar en Wayland")?
            }
            Entorno::X11 => xdotool(&["mousedown", "1"], "pulsar el botón para arrastrar en X11")?,
            Entorno::SinEscritorio => {
                return Err(
                    "Arrastrar: no hay escritorio gráfico en este entorno. «Sin verificar»."
                        .into(),
                )
            }
        }
        // Aunque un paso intermedio falle, se intenta soltar siempre.
        let mut resultado: Result<(), String> = Ok(());
        for k in 1..=10 {
            let ix = x1 + ((x2 - x1) as i64 * k as i64 / 10) as i32;
            let iy = y1 + ((y2 - y1) as i64 * k as i64 / 10) as i32;
            if let Err(e) = mover_cursor_sistema(ix, iy) {
                resultado = Err(e);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let soltar = match entorno() {
            Entorno::Hyprland | Entorno::Wayland => {
                ydotool(&["click", "0x80"], "soltar el botón tras arrastrar en Wayland")
            }
            Entorno::X11 => xdotool(&["mouseup", "1"], "soltar el botón tras arrastrar en X11"),
            Entorno::SinEscritorio => Ok(()),
        };
        match (resultado, soltar) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(e), Ok(())) => Err(e),
            (Ok(()), Err(e)) => Err(format!(
                "Arrastré, pero no pude soltar el botón: {e} Suelta tú con un clic si quedó pulsado."
            )),
            (Err(e), Err(e2)) => Err(format!("{e} Además, no pude soltar el botón: {e2}")),
        }
    })();
    con_restauracion(accion, antes, restaurar)
}

/// Rueda en (x, y): `pasos > 0` hacia abajo, `pasos < 0` hacia arriba.
pub fn rueda(x: i32, y: i32, pasos: i32) -> Result<(), String> {
    if pasos == 0 {
        return Ok(());
    }
    if pasos.abs() > 100 {
        return Err(format!(
            "Rueda: {pasos} pasos es demasiado (máximo 100 por acción, por seguridad)."
        ));
    }
    let antes = cursor_real();
    let accion = (|| -> Result<(), String> {
        mover_cursor_sistema(x, y)?;
        match entorno() {
            Entorno::Hyprland | Entorno::Wayland => ydotool(
                // ydotool: hay que dar -x y -y; -y negativo baja la lista
                // (comprobado en Hyprland), así que se invierte el signo
                // para mantener «pasos > 0 = abajo».
                &["mousemove", "--wheel", "-x", "0", "-y", &(-pasos).to_string()],
                "usar la rueda en Wayland",
            ),
            Entorno::X11 => {
                // Botón 5 = abajo, botón 4 = arriba.
                let boton = if pasos > 0 { "5" } else { "4" };
                xdotool(
                    &["click", "--repeat", &pasos.abs().to_string(), boton],
                    "usar la rueda en X11",
                )
            }
            Entorno::SinEscritorio => Err(
                "Rueda: no hay escritorio gráfico en este entorno. «Sin verificar».".into(),
            ),
        }
    })();
    con_restauracion(accion, antes, true)
}

const MAX_TEXTO: usize = 10_000;

fn validar_texto(texto: &str, que: &str) -> Result<(), String> {
    if texto.chars().count() > MAX_TEXTO {
        return Err(format!(
            "{que}: texto demasiado largo (máximo {MAX_TEXTO} caracteres por acción)."
        ));
    }
    Ok(())
}

pub fn teclear(texto: &str) -> Result<(), String> {
    if texto.is_empty() {
        return Ok(());
    }
    validar_texto(texto, "Escribir")?;
    // ydotool/xdotool escriben despacio: timeout según longitud.
    let timeout = (15 + texto.chars().count() as u64 / 20).min(180);
    match entorno() {
        Entorno::Hyprland | Entorno::Wayland => {
            exigir("ydotool", "escribir en Wayland (daemon ydotoold + /dev/uinput)")?;
            correr_ok(&["ydotool", "type", "--", texto], timeout, "Escribir texto")
                .map_err(|e| format!("{e}{}", pista_ydotool()))?;
            Ok(())
        }
        Entorno::X11 => {
            exigir("xdotool", "escribir en X11")?;
            correr_ok(
                &["xdotool", "type", "--clearmodifiers", "--", texto],
                timeout,
                "Escribir texto",
            )?;
            Ok(())
        }
        Entorno::SinEscritorio => Err(
            "Escribir: no hay escritorio gráfico en este entorno. «Sin verificar».".into(),
        ),
    }
}

/// Código evdev de una tecla simple, para `ydotool key`.
fn codigo_evdev(tecla: &str) -> Option<u16> {
    let letras: [u16; 26] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47,
        17, 45, 21, 44,
    ];
    if tecla.len() == 1 {
        let c = tecla.chars().next()?;
        if c.is_ascii_lowercase() {
            return Some(letras[(c as u8 - b'a') as usize]);
        }
        if c.is_ascii_digit() {
            // 1..9 -> 2..10, 0 -> 11
            return Some(if c == '0' { 11 } else { c as u16 - b'1' as u16 + 2 });
        }
    }
    Some(match tecla {
        "esc" | "escape" => 1,
        "backspace" => 14,
        "tab" => 15,
        "enter" | "return" => 28,
        "space" => 57,
        "minus" | "-" => 12,
        "equal" | "=" => 13,
        "leftbracket" | "[" => 26,
        "rightbracket" | "]" => 27,
        "semicolon" | ";" => 39,
        "apostrophe" | "quote" | "'" => 40,
        "grave" | "`" => 41,
        "backslash" | "\\" => 43,
        "comma" | "," => 51,
        "period" | "." => 52,
        "slash" | "/" => 53,
        "f1" => 59,
        "f2" => 60,
        "f3" => 61,
        "f4" => 62,
        "f5" => 63,
        "f6" => 64,
        "f7" => 65,
        "f8" => 66,
        "f9" => 67,
        "f10" => 68,
        "f11" => 87,
        "f12" => 88,
        "home" => 102,
        "up" => 103,
        "pageup" | "prior" => 104,
        "left" => 105,
        "right" => 106,
        "end" => 107,
        "down" => 108,
        "pagedown" | "next" => 109,
        "insert" => 110,
        "delete" | "del" => 111,
        _ => return None,
    })
}

/// Nombre de tecla para `xdotool key`.
fn nombre_xdotool(tecla: &str) -> Option<String> {
    if tecla.len() == 1 && tecla.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false) {
        return Some(tecla.to_string());
    }
    let nombre = match tecla {
        "enter" | "return" => "Return",
        "esc" | "escape" => "Escape",
        "tab" => "Tab",
        "space" => "space",
        "backspace" => "BackSpace",
        "delete" | "del" => "Delete",
        "insert" => "Insert",
        "home" => "Home",
        "end" => "End",
        "pageup" | "prior" => "Prior",
        "pagedown" | "next" => "Next",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "minus" | "-" => "minus",
        "equal" | "=" => "equal",
        "comma" | "," => "comma",
        "period" | "." => "period",
        "slash" | "/" => "slash",
        "semicolon" | ";" => "semicolon",
        "apostrophe" | "quote" | "'" => "apostrophe",
        "grave" | "`" => "grave",
        "leftbracket" | "[" => "bracketleft",
        "rightbracket" | "]" => "bracketright",
        "backslash" | "\\" => "backslash",
        f if f.starts_with('f')
            && f[1..].parse::<u32>().map(|n| (1..=12).contains(&n)).unwrap_or(false) =>
        {
            return Some(f.to_uppercase());
        }
        _ => return None,
    };
    Some(nombre.to_string())
}

pub fn tecla(combo: &str) -> Result<(), String> {
    let combo_limpio = combo.trim().to_lowercase();
    if combo_limpio.is_empty() {
        return Err("Tecla: combinación vacía (ejemplos: enter, ctrl+c, alt+tab).".into());
    }
    let partes: Vec<&str> = combo_limpio.split('+').map(|p| p.trim()).collect();
    if partes.iter().any(|p| p.is_empty()) {
        return Err(format!("Tecla: combinación no válida «{combo}»."));
    }
    let (modificadores, tecla_final) = partes.split_at(partes.len() - 1);
    let tecla_final = tecla_final[0];
    // Bloqueos duros, iguales que en el resto de ManoSegura.
    let tiene = |m: &str| modificadores.contains(&m);
    if modificadores
        .iter()
        .any(|m| matches!(*m, "win" | "windows" | "super" | "meta" | "cmd"))
        || matches!(tecla_final, "win" | "windows" | "super" | "meta")
    {
        return Err("Tecla: la tecla Super/Windows no está permitida.".into());
    }
    if (tiene("alt") && tecla_final == "f4")
        || ((tiene("ctrl") || tiene("control"))
            && tiene("alt")
            && matches!(tecla_final, "del" | "delete"))
        || ((tiene("ctrl") || tiene("control"))
            && tiene("shift")
            && matches!(tecla_final, "esc" | "escape"))
    {
        return Err(format!("Tecla: combinación bloqueada por seguridad: {combo}"));
    }
    for m in modificadores {
        if !matches!(*m, "ctrl" | "control" | "alt" | "shift") {
            return Err(format!(
                "Tecla: modificador no válido «{m}» (usa ctrl, alt o shift)."
            ));
        }
    }
    match entorno() {
        Entorno::Hyprland | Entorno::Wayland => {
            let codigo = codigo_evdev(tecla_final).ok_or_else(|| {
                format!(
                    "Tecla: «{tecla_final}» no está traducida para ydotool en esta versión; \
                     usa una tecla simple, F1-F12, flechas o Ctrl/Alt/Shift+letra."
                )
            })?;
            // evdev: ctrl=29, shift=42, alt=56. Pulsar modificadores y tecla,
            // soltar en orden inverso, todo en una sola invocación.
            let codigos_mod: Vec<u16> = modificadores
                .iter()
                .map(|m| match *m {
                    "shift" => 42,
                    "alt" => 56,
                    _ => 29,
                })
                .collect();
            let mut args: Vec<String> = Vec::new();
            for c in &codigos_mod {
                args.push(format!("{c}:1"));
            }
            args.push(format!("{codigo}:1"));
            args.push(format!("{codigo}:0"));
            for c in codigos_mod.iter().rev() {
                args.push(format!("{c}:0"));
            }
            let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            let mut argv: Vec<&str> = vec!["key"];
            argv.extend_from_slice(&refs);
            ydotool(&argv, "pulsar teclas en Wayland")
        }
        Entorno::X11 => {
            let nombre = nombre_xdotool(tecla_final).ok_or_else(|| {
                format!("Tecla: «{tecla_final}» no reconocida (usa enter, esc, tab, flechas, F1-F12 o una letra).")
            })?;
            let mut partes_x: Vec<String> = modificadores
                .iter()
                .map(|m| match *m {
                    "control" => "ctrl".to_string(),
                    otro => otro.to_string(),
                })
                .collect();
            partes_x.push(nombre);
            let combo_x = partes_x.join("+");
            xdotool(&["key", "--clearmodifiers", &combo_x], "pulsar teclas en X11")
        }
        Entorno::SinEscritorio => Err(
            "Tecla: no hay escritorio gráfico en este entorno. «Sin verificar».".into(),
        ),
    }
}

/// Pegar: portapapeles del sistema si hay herramienta (`wl-copy` en
/// Wayland, `xclip` en X11) y luego Ctrl+V; si no la hay, se escribe el
/// texto con `teclear` (documentado: el resultado visible es el mismo,
/// pero no pasa por el portapapeles).
pub fn pegar(texto: &str) -> Result<(), String> {
    if texto.is_empty() {
        return Ok(());
    }
    validar_texto(texto, "Pegar")?;
    let herramienta = match entorno() {
        Entorno::Hyprland | Entorno::Wayland => {
            which("wl-copy").map(|_| vec!["wl-copy".to_string()])
        }
        Entorno::X11 => which("xclip")
            .map(|_| vec!["xclip".to_string(), "-selection".into(), "clipboard".into()]),
        Entorno::SinEscritorio => None,
    };
    let argv = match herramienta {
        Some(a) => a,
        None => {
            if entorno() == Entorno::SinEscritorio {
                return Err(
                    "Pegar: no hay escritorio gráfico en este entorno. «Sin verificar».".into(),
                );
            }
            // Sin wl-copy/xclip: se escribe el texto en su lugar.
            return teclear(texto);
        }
    };
    // wl-copy/xclip se quedan en segundo plano sirviendo el portapapeles:
    // salida a null para no quedarnos esperando a su proceso hijo.
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Pegar: no se pudo ejecutar «{}»: {e}", argv[0]))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(texto.as_bytes())
            .map_err(|e| format!("Pegar: no se pudo pasar el texto al portapapeles: {e}"))?;
    }
    let limite = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(estado)) => {
                if !estado.success() {
                    return Err(format!(
                        "Pegar: «{}» falló al poner el texto en el portapapeles (código {}).",
                        argv[0],
                        estado.code().map(|c| c.to_string()).unwrap_or_else(|| "señal".into())
                    ));
                }
                break;
            }
            Ok(None) => {
                if Instant::now() >= limite {
                    let _ = child.kill();
                    return Err(format!(
                        "Pegar: «{}» no respondió en 5 s; no se pegó nada.",
                        argv[0]
                    ));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("Pegar: error esperando a «{}»: {e}", argv[0])),
        }
    }
    tecla("ctrl+v").map_err(|e| {
        format!("El texto quedó en el portapapeles, pero no pude pulsar Ctrl+V: {e}")
    })
}

pub fn arbol_texto(ventana: &VentanaInfo) -> Result<Vec<String>, String> {
    Err(format!(
        "Árbol de elementos de «{}»: no disponible de forma fiable en Linux \
         (Wayland/X11 no exponen un árbol como UI Automation de Windows). \
         «Sin verificar»: usa captura eco + clic por coordenadas.",
        recortar(&ventana.titulo, 80)
    ))
}

// --------------------------------------------------------- consentimiento

/// Diálogo del sistema (`zenity` o `kdialog`). Sin diálogo disponible o
/// sin respuesta dentro del timeout devuelve `false`: nunca permiso por
/// defecto.
pub fn consentimiento(titulo: &str, mensaje: &str, timeout_s: u64) -> bool {
    if entorno() == Entorno::SinEscritorio {
        return false;
    }
    let timeout = if timeout_s == 0 { 30 } else { timeout_s.min(600) };
    let titulo = recortar(titulo, 120);
    let mensaje = recortar(mensaje, 2000);
    if which("zenity").is_some() {
        let arg_titulo = format!("--title={titulo}");
        let arg_texto = format!("--text={mensaje}");
        let arg_timeout = format!("--timeout={timeout}");
        match correr(
            &[
                "zenity",
                "--question",
                &arg_titulo,
                &arg_texto,
                "--ok-label=Permitir",
                "--cancel-label=Cancelar",
                &arg_timeout,
            ],
            timeout + 5,
        ) {
            Ok(salida) => !salida.timeout && salida.codigo == Some(0),
            Err(_) => false,
        }
    } else if which("kdialog").is_some() {
        // kdialog no tiene timeout propio: lo impone correr matando el diálogo.
        match correr(&["kdialog", "--title", &titulo, "--yesno", &mensaje], timeout) {
            Ok(salida) => !salida.timeout && salida.codigo == Some(0),
            Err(_) => false,
        }
    } else {
        false
    }
}

// ------------------------------------------------------------ aplicaciones

/// Nombre simple de aplicación: sin separadores de ruta, sin espacios, sin
/// metacaracteres. Ejemplos válidos: `firefox`, `code`, `org.kde.dolphin`.
fn validar_nombre_app(nombre: &str) -> Result<String, String> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.len() > 64 {
        return Err("Abrir aplicación: nombre vacío o demasiado largo.".into());
    }
    if nombre.starts_with('.') || nombre.starts_with('-') {
        return Err(format!(
            "Abrir aplicación: nombre no válido «{nombre}» (no puede empezar por «.» ni «-»)."
        ));
    }
    if !nombre
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
    {
        return Err(format!(
            "Abrir aplicación: usa solo el nombre simple del ejecutable, sin rutas, \
             espacios ni símbolos (ejemplos: firefox, code, dolphin). Recibido: «{nombre}»."
        ));
    }
    Ok(nombre.to_string())
}

pub fn abrir_aplicacion(nombre: &str) -> Result<(), String> {
    let nombre = validar_nombre_app(nombre)?;
    let exe = which(&nombre).ok_or_else(|| {
        format!("Abrir aplicación: no encuentro «{nombre}» en el PATH. Revisa el nombre del ejecutable.")
    })?;
    // Exec directo, sin shell y sin argumentos.
    let mut child = Command::new(&exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Abrir aplicación: no se pudo lanzar «{nombre}»: {e}"))?;
    // Si muere al instante con error, decirlo; si sigue vivo (o salió bien,
    // típico de lanzadores de instancia única), se da por abierta.
    std::thread::sleep(Duration::from_millis(200));
    match child.try_wait() {
        Ok(Some(estado)) if !estado.success() => Err(format!(
            "Abrir aplicación: «{nombre}» se cerró al instante con código {}.",
            estado.code().map(|c| c.to_string()).unwrap_or_else(|| "señal".into())
        )),
        _ => Ok(()),
    }
}

// ------------------------------------------------------------ administrador

/// ¿El proceso corre ya como root? (uid efectivo 0 en /proc/self/status)
pub fn es_admin() -> bool {
    let estado = match std::fs::read_to_string("/proc/self/status") {
        Ok(e) => e,
        Err(_) => return false,
    };
    for linea in estado.lines() {
        if let Some(resto) = linea.strip_prefix("Uid:") {
            // Uid: real efectivo guardado fs
            let efectivo = resto.split_whitespace().nth(1);
            return efectivo == Some("0");
        }
    }
    false
}

/// Pide autorización de administrador al sistema: aviso gráfico de polkit
/// (`pkexec true`) o `sudo -v` en esta terminal. La contraseña la escribe
/// el usuario SOLO en ese aviso: aquí nunca se lee ni se pasa. Esto no
/// eleva este proceso; valida/calienta la autorización para que los
/// comandos con `sudo` posteriores la usen (polkit/sudo pueden volver a
/// pedirla según su configuración).
pub fn activar_admin() -> Result<(), String> {
    if es_admin() {
        return Ok(());
    }
    if which("pkexec").is_some() {
        let verdadero = if Path::new("/usr/bin/true").exists() {
            "/usr/bin/true"
        } else {
            "/bin/true"
        };
        // Timeout amplio: el usuario tiene que escribir su contraseña en
        // el aviso del sistema.
        let salida = correr(&["pkexec", verdadero], 180)?;
        if salida.timeout {
            return Err(
                "Administrador: el aviso del sistema (pkexec/polkit) no se respondió en 180 s. \
                 Sigues en modo normal."
                    .into(),
            );
        }
        if salida.codigo == Some(0) {
            return Ok(());
        }
        return Err(format!(
            "Administrador NO activado: el aviso del sistema fue rechazado o cancelado \
             (pkexec código {}). Sigues en modo normal.",
            salida.codigo.map(|c| c.to_string()).unwrap_or_else(|| "señal".into())
        ));
    }
    if which("sudo").is_some() {
        if !std::io::stdin().is_terminal() {
            return Err(
                "Administrador: no hay pkexec/polkit y sudo necesita una terminal para su aviso. \
                 Instala tú: Arch/CachyOS: sudo pacman -S polkit (y tu agente polkit) | \
                 Debian/Ubuntu: sudo apt install policykit-1. ManoSegura no instala nada solo."
                    .into(),
            );
        }
        // sudo -v con la terminal heredada: la contraseña va directa a sudo.
        let mut child = Command::new("sudo")
            .arg("-v")
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("Administrador: no se pudo ejecutar sudo: {e}"))?;
        let limite = Instant::now() + Duration::from_secs(180);
        loop {
            match child.try_wait() {
                Ok(Some(estado)) => {
                    if estado.success() {
                        return Ok(());
                    }
                    return Err(
                        "Administrador NO activado: sudo rechazó la autorización. Sigues en modo normal."
                            .into(),
                    );
                }
                Ok(None) => {
                    if Instant::now() >= limite {
                        let _ = child.kill();
                        return Err(
                            "Administrador: sudo no se respondió en 180 s. Sigues en modo normal."
                                .into(),
                        );
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(format!("Administrador: error esperando a sudo: {e}")),
            }
        }
    }
    Err(
        "Administrador: sin pkexec ni sudo en este sistema. Instala tú: \
         Arch/CachyOS: sudo pacman -S polkit (y tu agente polkit) | \
         Debian/Ubuntu: sudo apt install policykit-1. ManoSegura no instala nada solo."
            .into(),
    )
}

// ---------------------------------------------------------------- consola

/// Divide un comando en argv respetando comillas simples/dobles y escapes,
/// sin shell. Metacaracteres de shell fuera de comillas = rechazo honesto:
/// en Linux la consola de ManoSegura no usa shell (sin tuberías,
/// redirecciones ni encadenados; el comando ya viene clasificado por
/// `logica` y aquí solo se ejecuta tal cual).
fn dividir_argv(comando: &str) -> Result<Vec<String>, String> {
    let mut argv: Vec<String> = Vec::new();
    let mut actual = String::new();
    let mut en_token = false;
    let mut comilla: Option<char> = None;
    let mut chars = comando.chars();
    while let Some(c) = chars.next() {
        match comilla {
            Some('\'') => {
                if c == '\'' {
                    comilla = None;
                } else {
                    actual.push(c);
                }
            }
            Some('"') => match c {
                '"' => comilla = None,
                '\\' => match chars.next() {
                    Some(siguiente @ ('"' | '\\' | '$' | '`')) => actual.push(siguiente),
                    Some(otro) => {
                        actual.push('\\');
                        actual.push(otro);
                    }
                    None => return Err("Consola: comilla doble sin cerrar.".into()),
                },
                _ => actual.push(c),
            },
            _ => match c {
                '\'' | '"' => {
                    comilla = Some(c);
                    en_token = true;
                }
                '\\' => match chars.next() {
                    Some(siguiente) => {
                        actual.push(siguiente);
                        en_token = true;
                    }
                    None => return Err("Consola: barra invertida final sin carácter.".into()),
                },
                c if c.is_whitespace() => {
                    if en_token {
                        argv.push(std::mem::take(&mut actual));
                        en_token = false;
                    }
                }
                ';' | '&' | '|' | '<' | '>' | '`' | '$' => {
                    return Err(format!(
                        "Consola sin shell en Linux: el carácter «{c}» (tuberías, redirecciones, \
                         encadenados o expansiones) no está disponible; ejecuta un solo comando \
                         con sus argumentos."
                    ));
                }
                _ => {
                    actual.push(c);
                    en_token = true;
                }
            },
        }
    }
    if comilla.is_some() {
        return Err("Consola: comilla sin cerrar en el comando.".into());
    }
    if en_token {
        argv.push(actual);
    }
    Ok(argv)
}

fn truncar_salida(salida: String) -> String {
    const MAX: usize = 8000;
    if salida.chars().count() <= MAX {
        salida
    } else {
        let aviso = "\n…[salida recortada a 8000 caracteres]";
        let corte: String = salida.chars().take(MAX - aviso.chars().count()).collect();
        format!("{corte}{aviso}")
    }
}

/// Ejecuta un comando ya clasificado por `logica`, sin shell (argv directo).
/// Con `sudo`, vía `pkexec` (aviso gráfico del sistema) o `sudo -n` (solo
/// vale la autorización ya concedida por el dueño; nunca pide la contraseña
/// por aquí). Timeout real: al vencer se mata el grupo de procesos.
/// Devuelve (código de salida, salida combinada recortada a 8000 caracteres).
pub fn ejecutar_consola(
    comando: &str,
    sudo: bool,
    timeout_s: u64,
    carpeta: &str,
) -> Result<(i32, String), String> {
    let mut argv = dividir_argv(comando)?;
    if argv.is_empty() {
        return Err("Consola: comando vacío.".into());
    }
    // El prefijo sudo/pkexec lo gestiona el flag, no el texto.
    if matches!(argv[0].as_str(), "sudo" | "pkexec") {
        if !sudo {
            return Err(
                "Consola: comando con sudo sin el modo ADMINISTRADOR activado por el dueño. \
                 La IA nunca pide contraseñas."
                    .into(),
            );
        }
        argv.remove(0);
        if argv.is_empty() {
            return Err("Consola: sudo sin comando.".into());
        }
    }

    let carpeta = carpeta.trim();
    let dir: PathBuf = if carpeta.is_empty() {
        std::env::current_dir()
            .map_err(|e| format!("Consola: no se pudo saber la carpeta actual: {e}"))?
    } else if let Some(resto) = carpeta.strip_prefix("~/") {
        match std::env::var_os("HOME") {
            Some(home) => PathBuf::from(home).join(resto),
            None => PathBuf::from(carpeta),
        }
    } else {
        PathBuf::from(carpeta)
    };
    if !dir.is_dir() {
        return Err(format!(
            "Consola: la carpeta «{}» no existe o no es una carpeta.",
            dir.display()
        ));
    }

    let timeout = if timeout_s == 0 {
        30
    } else {
        timeout_s.min(3600)
    };

    let mut cmd;
    let mut via_pkexec = false;
    if sudo {
        // pkexec/sudo con la ruta absoluta del programa ya clasificado.
        let programa = if argv[0].contains('/') {
            let p = PathBuf::from(&argv[0]);
            if es_ejecutable(&p) {
                p
            } else {
                return Err(format!(
                    "Consola sudo: no encuentro el ejecutable «{}».",
                    argv[0]
                ));
            }
        } else {
            which(&argv[0]).ok_or_else(|| {
                format!("Consola sudo: no encuentro «{}» en el PATH.", argv[0])
            })?
        };
        if which("pkexec").is_some() {
            via_pkexec = true;
            cmd = Command::new("pkexec");
            cmd.arg(&programa).args(&argv[1..]);
        } else if which("sudo").is_some() {
            cmd = Command::new("sudo");
            cmd.arg("-n").arg(&programa).args(&argv[1..]);
        } else {
            return Err(
                "Consola sudo: sin pkexec ni sudo en este sistema. Instala tú: \
                 Arch/CachyOS: sudo pacman -S polkit | Debian/Ubuntu: sudo apt install policykit-1."
                    .into(),
            );
        }
    } else {
        cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..]);
    }
    cmd.current_dir(&dir);

    let salida = correr_cmd(cmd, Duration::from_secs(timeout), None, true)
        .map_err(|e| format!("Consola: {e}"))?;
    let mut texto = salida.texto();
    let errores = String::from_utf8_lossy(&salida.stderr).into_owned();
    if !errores.trim().is_empty() {
        if !texto.is_empty() && !texto.ends_with('\n') {
            texto.push('\n');
        }
        texto.push_str("[stderr]\n");
        texto.push_str(&errores);
    }
    if salida.timeout {
        return Err(format!(
            "Consola: el comando superó {timeout} s y fue detenido (grupo de procesos matado): {comando}{}",
            if texto.trim().is_empty() {
                String::new()
            } else {
                format!("\nSalida parcial:\n{}", recortar(texto.trim(), 2000))
            }
        ));
    }
    let codigo = salida.codigo.unwrap_or(-1);
    if via_pkexec && (codigo == 126 || codigo == 127) {
        texto.push_str(
            "\n[pkexec: autorización rechazada, cancelada o no concedida en el aviso del sistema]",
        );
    }
    Ok((codigo, truncar_salida(texto)))
}

// ------------------------------------------------------- herramientas

/// Mensajes en español de lo que falta para trabajar en este entorno, con
/// el comando de instalación sugerido. Nunca instala nada.
pub fn herramientas_faltantes() -> Vec<String> {
    let mut faltan = Vec::new();
    let comprobar = |herramienta: &str, para: &str, faltan: &mut Vec<String>| {
        if which(herramienta).is_none() {
            faltan.push(mensaje_falta(herramienta, para));
        }
    };
    match entorno() {
        Entorno::Hyprland => {
            comprobar("hyprctl", "listar monitores y ventanas en Hyprland", &mut faltan);
            comprobar("grim", "capturar la pantalla en Wayland", &mut faltan);
            comprobar("ydotool", "ratón y teclado virtuales en Wayland", &mut faltan);
            if which("zenity").is_none() && which("kdialog").is_none() {
                faltan.push(mensaje_falta(
                    "zenity",
                    "mostrar el diálogo de consentimiento (o kdialog)",
                ));
            }
            comprobar("wl-copy", "pegar por el portapapeles en Wayland (opcional: sin él se escribe el texto)", &mut faltan);
        }
        Entorno::Wayland => {
            comprobar("wlr-randr", "listar monitores en Wayland", &mut faltan);
            comprobar("grim", "capturar la pantalla en Wayland", &mut faltan);
            comprobar("ydotool", "ratón y teclado virtuales en Wayland", &mut faltan);
            if which("zenity").is_none() && which("kdialog").is_none() {
                faltan.push(mensaje_falta(
                    "zenity",
                    "mostrar el diálogo de consentimiento (o kdialog)",
                ));
            }
            comprobar("wl-copy", "pegar por el portapapeles en Wayland (opcional: sin él se escribe el texto)", &mut faltan);
            faltan.push(
                "Wayland sin Hyprland: listar ventanas no es fiable sin el compositor \
                 («Sin verificar»); en TitanOS/Hyprland se usa hyprctl."
                    .to_string(),
            );
        }
        Entorno::X11 => {
            comprobar("xdotool", "ventanas, ratón y teclado en X11", &mut faltan);
            comprobar("maim", "capturar la pantalla en X11", &mut faltan);
            comprobar("xrandr", "listar monitores en X11", &mut faltan);
            if which("zenity").is_none() && which("kdialog").is_none() {
                faltan.push(mensaje_falta(
                    "zenity",
                    "mostrar el diálogo de consentimiento (o kdialog)",
                ));
            }
            comprobar("xclip", "pegar por el portapapeles en X11 (opcional: sin él se escribe el texto)", &mut faltan);
        }
        Entorno::SinEscritorio => {
            faltan.push(
                "Sin escritorio gráfico en este entorno (ni Hyprland/Wayland ni X11): \
                 monitores, ventanas, captura y control no están disponibles. «Sin lectura»."
                    .to_string(),
            );
        }
    }
    // ydotool sin daemon no sirve: avisar si no se ve su socket.
    if entorno().es_wayland() && which("ydotool").is_some() {
        let socket_env = std::env::var_os("YDOTOOL_SOCKET").map(PathBuf::from);
        let uid = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|e| {
                e.lines()
                    .find_map(|l| l.strip_prefix("Uid:"))
                    .and_then(|r| r.split_whitespace().next().map(|s| s.to_string()))
            })
            .unwrap_or_default();
        let candidatos = [
            socket_env,
            Some(PathBuf::from(format!("/run/user/{uid}/.ydotool_socket"))),
            Some(PathBuf::from("/tmp/.ydotool_socket")),
        ];
        if !candidatos
            .iter()
            .flatten()
            .any(|p| p.exists())
        {
            faltan.push(
                "ydotool está instalado pero no veo el socket de su daemon ydotoold \
                 («Sin verificar»): actívalo tú con: systemctl --user enable --now ydotool, \
                 y revisa el acceso a /dev/uinput (regla udev de ejemplo incluida)."
                    .to_string(),
            );
        }
    }
    if which("pkexec").is_none() && which("sudo").is_none() {
        faltan.push(mensaje_falta(
            "pkexec",
            "el modo administrador (aviso del sistema)",
        ));
    }
    faltan
}
