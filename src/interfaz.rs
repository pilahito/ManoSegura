//! Panel del dueño de ManoSegura (egui 0.29), con diseño propio premium:
//! tema oscuro pulido, acento verde ManoSegura, tarjetas redondeadas con
//! sombra, iconos vectoriales dibujados en código y estados semánticos
//! (verde activa, ámbar pausa/control total, rojo pánico, violeta
//! administrador). Todo el texto sale de las tablas de `idiomas.rs` en
//! español (es-ES), inglés, chino simplificado (zh-CN) o japonés (ja),
//! según el selector del panel, guardado en config y aplicado al instante.
//!
//! El panel lee el estado de disco (con recarga periódica) y las acciones del
//! dueño guardan el estado y quedan auditadas, igual que los comandos.

use std::time::Duration;

use eframe::egui::{
    self, epaint::EllipseShape, Align, Align2, Color32, FontId, Frame, Id, Label, Layout, Margin,
    Pos2, RichText, Rounding, Sense, Shape, Stroke, TextStyle, Vec2,
};

use crate::estado::{ahora_unix, auditar, dir_estado, leer_auditoria, Config, Estado};
use crate::idiomas::{
    aviso_fuente_cjk, descripcion_gesto, hay_fuente_cjk, instalar_fuente_cjk, nombre_gesto,
    texto as t, traducir_dato_conocido, Idioma,
};
use crate::logica::{estado_visual, icono_accion, Gesto, MonitorInfo, Nivel};
use crate::mano::dibujar_mano;
use crate::plataforma;

// ---------------------------------------------------------------------------
// Paleta ManoSegura
// ---------------------------------------------------------------------------

const FONDO: Color32 = Color32::from_rgb(0x0B, 0x10, 0x16);
const FONDO_ALTO: Color32 = Color32::from_rgb(0x10, 0x18, 0x22);
const TARJETA: Color32 = Color32::from_rgb(0x16, 0x20, 0x2C);
const TARJETA_ALTA: Color32 = Color32::from_rgb(0x1C, 0x29, 0x38);
const BORDE: Color32 = Color32::from_rgb(0x28, 0x38, 0x4A);
const TEXTO: Color32 = Color32::from_rgb(0xEC, 0xF2, 0xF7);
const SUAVE: Color32 = Color32::from_rgb(0x9A, 0xA9, 0xBA);
const TENUE: Color32 = Color32::from_rgb(0x6B, 0x7B, 0x8C);
const ACENTO: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
const AMBAR: Color32 = Color32::from_rgb(0xFF, 0xC4, 0x40);
const ROJO: Color32 = Color32::from_rgb(0xF0, 0x55, 0x55);
const VIOLETA: Color32 = Color32::from_rgb(0xB4, 0x8C, 0xFF);
const GRIS: Color32 = Color32::from_rgb(0x7A, 0x87, 0x94);
const OSCURO: Color32 = Color32::from_rgb(0x0A, 0x14, 0x10);

/// Color con alfa relativo (0.0–1.0).
fn alfa(color: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (a as f32 * factor.clamp(0.0, 1.0)) as u8)
}

/// Nombre de color semántico de la lógica → color del tema.
fn color_semantico(nombre: &str) -> Color32 {
    match nombre {
        "verde" => ACENTO,
        "ambar" | "ámbar" => AMBAR,
        "rojo" => ROJO,
        "violeta" => VIOLETA,
        _ => GRIS,
    }
}

/// Bytes en formato legible (KB/MB/GB; coma decimal solo en español).
fn formato_bytes(bytes: u64, idioma: Idioma) -> String {
    let separador = if idioma == Idioma::Es { "," } else { "." };
    let valor = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", valor / 1024.0).replace('.', separador)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", valor / (1024.0 * 1024.0)).replace('.', separador)
    } else {
        format!("{:.2} GB", valor / (1024.0 * 1024.0 * 1024.0)).replace('.', separador)
    }
}

/// Cuenta atrás `mm:ss` (o `h:mm:ss` si pasa de una hora).
fn formato_cuenta(segundos: f64) -> String {
    let total = segundos.max(0.0).ceil() as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Nombre del nivel de permiso en el idioma del panel.
fn nivel_texto(nivel: Nivel, idioma: Idioma) -> &'static str {
    t(
        idioma,
        match nivel {
            Nivel::Ver => "nivel_ver",
            Nivel::Control => "nivel_control",
            Nivel::Consola => "nivel_consola",
        },
    )
}

/// Clave de la pastilla de estado según la situación («activa», «pausa»…).
fn estado_clave(situacion: &str) -> &'static str {
    match situacion {
        "activa" => "estado_activa",
        "pausa" => "estado_pausa",
        "espera" => "estado_espera",
        "desactivada" => "estado_desactivada",
        _ => "estado_inactiva",
    }
}

/// Lee un campo de texto de una línea de auditoría, con claves alternativas.
fn campo_texto(valor: &serde_json::Value, claves: &[&str]) -> String {
    for clave in claves {
        match valor.get(clave) {
            Some(serde_json::Value::String(s)) if !s.is_empty() => return s.clone(),
            Some(serde_json::Value::Number(n)) => return n.to_string(),
            Some(serde_json::Value::Bool(b)) => return b.to_string(),
            _ => {}
        }
    }
    String::new()
}

/// Cuándo ocurrió una línea de auditoría. La auditoría guarda la hora Unix
/// numérica: se muestra como tiempo relativo en el idioma del panel («hace 5 min»), sin depender
/// de la zona horaria. Si viniera como texto, se extrae «HH:MM:SS».
fn campo_hora(valor: &serde_json::Value, idioma: Idioma) -> String {
    for clave in ["hora", "tiempo", "fecha", "ts", "timestamp"] {
        match valor.get(clave) {
            Some(serde_json::Value::Number(n)) => {
                if let Some(ts) = n.as_f64() {
                    let hace = (ahora_unix() - ts).max(0.0);
                    // Plantillas por idioma: el orden («hace 5 min» /
                    // «5 min ago» / «5 分钟前» / «5 分前») lo manda la tabla.
                    let (clave, cantidad) = if hace < 50.0 {
                        return t(idioma, "ahora").to_string();
                    } else if hace < 3600.0 {
                        ("hace_min", (hace / 60.0).round())
                    } else if hace < 86400.0 {
                        ("hace_horas", (hace / 3600.0).round())
                    } else {
                        ("hace_dias", (hace / 86400.0).round())
                    };
                    return t(idioma, clave).replace("{n}", &format!("{cantidad:.0}"));
                }
            }
            Some(serde_json::Value::String(cruda)) if !cruda.is_empty() => {
                // De «2026-12-18 11:30:52» o «...T11:30:52» queda la hora.
                let parte = cruda
                    .rsplit([' ', 'T'])
                    .next()
                    .unwrap_or(cruda)
                    .trim_end_matches('Z');
                return parte.chars().take(8).collect();
            }
            _ => {}
        }
    }
    "—".to_string()
}

/// Recorta un texto largo para que no rompa la tarjeta.
fn recortar(texto: &str, maximo: usize) -> String {
    if texto.chars().count() <= maximo {
        texto.to_string()
    } else {
        let corte: String = texto.chars().take(maximo.saturating_sub(1)).collect();
        format!("{corte}…")
    }
}

// ---------------------------------------------------------------------------
// Tema
// ---------------------------------------------------------------------------

/// Aplica el tema ManoSegura al contexto (visual + tipografía + espaciados).
/// Es idempotente: llamarlo en cada fotograma no reinicia el estilo.
pub fn aplicar_tema(ctx: &egui::Context) {
    let id = Id::new("manosegura_tema_aplicado");
    let ya = ctx.data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));
    if ya {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id, true));

    // Fuente CJK del sistema (si la hay): el selector muestra «简体中文» y
    // «日本語» en cualquier idioma, así que se carga siempre. El panel
    // vuelve a pedirla con su idioma para la cara preferida (SC/JP).
    instalar_fuente_cjk(ctx, Idioma::Es);

    let mut visuales = egui::Visuals::dark();
    visuales.override_text_color = Some(TEXTO);
    visuales.panel_fill = FONDO;
    visuales.window_fill = TARJETA;
    visuales.faint_bg_color = TARJETA_ALTA;
    visuales.extreme_bg_color = FONDO;
    visuales.code_bg_color = FONDO_ALTO;
    visuales.hyperlink_color = ACENTO;
    visuales.warn_fg_color = AMBAR;
    visuales.error_fg_color = ROJO;
    visuales.window_stroke = Stroke::new(1.0_f32, BORDE);
    visuales.window_rounding = Rounding::same(18.0);
    visuales.menu_rounding = Rounding::same(12.0);
    visuales.button_frame = true;
    visuales.selection.bg_fill = alfa(ACENTO, 0.32);
    visuales.selection.stroke = Stroke::new(1.0_f32, ACENTO);

    let redondeo = Rounding::same(10.0);
    let widget = |relleno: Color32, borde: Color32, texto: Color32| egui::style::WidgetVisuals {
        bg_fill: relleno,
        weak_bg_fill: relleno,
        bg_stroke: Stroke::new(1.0_f32, borde),
        fg_stroke: Stroke::new(1.4_f32, texto),
        rounding: redondeo,
        expansion: 0.0,
    };
    visuales.widgets.noninteractive = widget(TARJETA, BORDE, TEXTO);
    visuales.widgets.inactive = widget(TARJETA_ALTA, BORDE, TEXTO);
    visuales.widgets.hovered = widget(
        Color32::from_rgb(0x24, 0x34, 0x46),
        alfa(ACENTO, 0.65),
        TEXTO,
    );
    visuales.widgets.active = widget(alfa(ACENTO, 0.28), ACENTO, TEXTO);
    visuales.widgets.open = widget(TARJETA_ALTA, alfa(ACENTO, 0.65), TEXTO);
    ctx.set_visuals(visuales);

    ctx.style_mut(|estilo| {
        estilo.spacing.item_spacing = Vec2::new(10.0, 8.0);
        estilo.spacing.button_padding = Vec2::new(14.0, 9.0);
        estilo.spacing.interact_size = Vec2::new(42.0, 30.0);
        estilo.spacing.indent = 18.0;
        estilo.animation_time = 0.12;
        estilo
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(30.0));
        estilo
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        estilo
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.5));
        estilo
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.5));
        estilo
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(12.5));
    });
}

/// Fondo de pantalla: degradado vertical, resplandores de acento y rejilla de
/// puntos muy tenue. Se pinta una vez por fotograma tras el contenido.
fn fondo_pantalla(painter: &egui::Painter, rect: egui::Rect) {
    let bandas = 24;
    for i in 0..bandas {
        let f = i as f32 / bandas as f32;
        let mezclar = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f) as u8;
        let color = Color32::from_rgb(
            mezclar(0x0E, 0x09),
            mezclar(0x16, 0x0E),
            mezclar(0x20, 0x14),
        );
        let y0 = rect.top() + rect.height() * f;
        let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bandas as f32) + 1.0;
        painter.rect_filled(
            egui::Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1)),
            Rounding::same(0.0),
            color,
        );
    }
    // Resplandores: verde arriba a la izquierda, violeta arriba a la derecha.
    for (centro, radio, color, fuerza) in [
        (Pos2::new(rect.left() + 180.0, rect.top() - 60.0), 420.0, ACENTO, 0.10),
        (Pos2::new(rect.right() - 140.0, rect.top() - 80.0), 460.0, VIOLETA, 0.08),
        (Pos2::new(rect.right() - 260.0, rect.bottom() + 40.0), 380.0, ACENTO, 0.05),
    ] {
        for paso in 0..4 {
            let f = 1.0 - paso as f32 / 4.0;
            painter.circle_filled(centro, radio * f, alfa(color, fuerza * 0.35));
        }
    }
    // Rejilla de puntos tenue.
    let paso = 38.0;
    let mut y = rect.top() + paso;
    while y < rect.bottom() {
        let mut x = rect.left() + paso;
        while x < rect.right() {
            painter.circle_filled(Pos2::new(x, y), 1.1, alfa(TEXTO, 0.045));
            x += paso;
        }
        y += paso;
    }
}

/// Marco de tarjeta: sombra suave, relleno, borde y luz superior.
fn marco_tarjeta(painter: &egui::Painter, rect: egui::Rect, acento: Option<Color32>) {
    let redondeo = Rounding::same(16.0);
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 7.0)),
        redondeo,
        alfa(Color32::BLACK, 0.38),
    );
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 3.0)),
        redondeo,
        alfa(Color32::BLACK, 0.22),
    );
    painter.rect_filled(rect, redondeo, TARJETA);
    // Luz superior: degradado corto dentro de la tarjeta.
    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 46.0)),
        Rounding {
            nw: 16.0,
            ne: 16.0,
            sw: 0.0,
            se: 0.0,
        },
        alfa(TEXTO, 0.028),
    );
    painter.rect_stroke(rect, redondeo, Stroke::new(1.0_f32, BORDE));
    if let Some(color) = acento {
        // Filete de acento en el borde izquierdo.
        painter.rect_filled(
            egui::Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.top() + 14.0),
                Pos2::new(rect.left() + 4.0, rect.bottom() - 14.0),
            ),
            Rounding::same(2.0),
            color,
        );
        painter.rect_stroke(rect, redondeo, Stroke::new(1.0_f32, alfa(color, 0.45)));
    }
}

// ---------------------------------------------------------------------------
// Iconos vectoriales (sin emoji: trazos de egui)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Icono {
    Monitor,
    Ventana,
    Candado,
    Ojo,
    Ahorro,
    Vista,
    Registro,
    Escudo,
    Globo,
    Pausa,
    Play,
    Panico,
    CerrarSesion,
    Reactivar,
}

/// Dibuja un icono de línea centrado en `centro`, de tamaño `tamano`.
fn dibujar_icono(painter: &egui::Painter, centro: Pos2, tamano: f32, icono: Icono, color: Color32) {
    let u = tamano / 2.0;
    let trazo = Stroke::new((tamano * 0.085).max(1.5), color);
    let p = |x: f32, y: f32| centro + Vec2::new(x * u, y * u);
    let caja = |x0: f32, y0: f32, x1: f32, y1: f32, redondeo: f32| {
        painter.rect_stroke(
            egui::Rect::from_min_max(p(x0, y0), p(x1, y1)),
            Rounding::same(redondeo * u),
            trazo,
        );
    };
    match icono {
        Icono::Monitor => {
            caja(-0.92, -0.72, 0.92, 0.48, 0.14);
            painter.line_segment([p(0.0, 0.48), p(0.0, 0.78)], trazo);
            painter.line_segment([p(-0.45, 0.86), p(0.45, 0.86)], trazo);
            painter.circle_filled(p(0.0, -0.12), u * 0.13, color);
        }
        Icono::Ventana => {
            caja(-0.88, -0.78, 0.88, 0.82, 0.14);
            painter.line_segment([p(-0.88, -0.38), p(0.88, -0.38)], trazo);
            for x in [0.34, 0.58, 0.82] {
                painter.circle_filled(p(x - 0.14, -0.58), u * 0.07, color);
            }
            painter.line_segment([p(-0.62, 0.02), p(0.30, 0.02)], trazo);
            painter.line_segment([p(-0.62, 0.36), p(0.55, 0.36)], trazo);
        }
        Icono::Candado => {
            caja(-0.62, -0.08, 0.62, 0.85, 0.16);
            let puntos: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 16.0);
                    p(-a.cos() * 0.40, -0.08 - a.sin() * 0.62)
                })
                .collect();
            painter.add(Shape::line(puntos, trazo));
            painter.circle_filled(p(0.0, 0.30), u * 0.14, color);
            painter.line_segment([p(0.0, 0.36), p(0.0, 0.58)], trazo);
        }
        Icono::Ojo => {
            let puntos: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let f = i as f32 / 24.0;
                    let x = -0.95 + f * 1.9;
                    let y = -(1.0 - (x / 0.95).powi(2)).max(0.0).sqrt() * 0.58;
                    p(x, y)
                })
                .collect();
            painter.add(Shape::line(puntos, trazo));
            let puntos: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let f = i as f32 / 24.0;
                    let x = -0.95 + f * 1.9;
                    let y = (1.0 - (x / 0.95).powi(2)).max(0.0).sqrt() * 0.58;
                    p(x, y)
                })
                .collect();
            painter.add(Shape::line(puntos, trazo));
            painter.circle_stroke(centro, u * 0.34, trazo);
            painter.circle_filled(centro, u * 0.15, color);
        }
        Icono::Ahorro => {
            // Indicador de ahorro: arco y aguja.
            let puntos: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 - i as f32 / 24.0);
                    p(a.cos() * 0.88, 0.45 - a.sin() * 0.88)
                })
                .collect();
            painter.add(Shape::line(puntos, trazo));
            painter.line_segment([p(0.0, 0.45), p(0.52, -0.18)], trazo);
            painter.circle_filled(p(0.0, 0.45), u * 0.13, color);
            painter.line_segment([p(-0.88, 0.45), p(-0.66, 0.45)], trazo);
            painter.line_segment([p(0.66, 0.45), p(0.88, 0.45)], trazo);
        }
        Icono::Vista => {
            caja(-0.90, -0.66, 0.90, 0.78, 0.14);
            painter.line_segment([p(-0.90, -0.30), p(0.90, -0.30)], trazo);
            painter.circle_stroke(p(0.0, 0.24), u * 0.30, trazo);
            painter.circle_filled(p(0.0, 0.24), u * 0.12, color);
        }
        Icono::Registro => {
            for (i, y) in [-0.62_f32, -0.06, 0.50].iter().enumerate() {
                painter.circle_filled(p(-0.72, *y), u * 0.10, color);
                let fin = [0.78, 0.42, 0.64][i];
                painter.line_segment([p(-0.42, *y), p(fin, *y)], trazo);
            }
        }
        Icono::Escudo => {
            let puntos = vec![
                p(0.0, -0.92),
                p(0.72, -0.62),
                p(0.72, 0.10),
                p(0.0, 0.92),
                p(-0.72, 0.10),
                p(-0.72, -0.62),
            ];
            painter.add(Shape::closed_line(puntos, trazo));
            painter.add(Shape::line(
                vec![p(-0.34, 0.02), p(-0.08, 0.30), p(0.40, -0.34)],
                trazo,
            ));
        }
        Icono::Globo => {
            painter.circle_stroke(centro, u * 0.88, trazo);
            painter.add(Shape::Ellipse(EllipseShape {
                center: centro,
                radius: Vec2::new(u * 0.42, u * 0.88),
                fill: Color32::TRANSPARENT,
                stroke: trazo.into(),
            }));
            painter.line_segment([p(-0.88, 0.0), p(0.88, 0.0)], trazo);
        }
        Icono::Pausa => {
            for x in [-0.34_f32, 0.34] {
                painter.rect_filled(
                    egui::Rect::from_center_size(p(x, 0.0), Vec2::new(u * 0.34, u * 1.45)),
                    Rounding::same(u * 0.12),
                    color,
                );
            }
        }
        Icono::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(-0.45, -0.78), p(0.78, 0.0), p(-0.45, 0.78)],
                color,
                Stroke::NONE,
            ));
        }
        Icono::Panico => {
            let puntos: Vec<Pos2> = (0..8)
                .map(|i| {
                    let a = std::f32::consts::PI / 8.0 + i as f32 * std::f32::consts::PI / 4.0;
                    p(a.cos() * 0.92, a.sin() * 0.92)
                })
                .collect();
            painter.add(Shape::closed_line(puntos, trazo));
            painter.line_segment([p(0.0, -0.48), p(0.0, 0.18)], trazo);
            painter.circle_filled(p(0.0, 0.48), u * 0.11, color);
        }
        Icono::CerrarSesion => {
            caja(-0.78, -0.88, 0.30, 0.88, 0.12);
            painter.add(Shape::line(
                vec![p(-0.10, 0.0), p(0.72, 0.0)],
                trazo,
            ));
            painter.add(Shape::line(
                vec![p(0.42, -0.34), p(0.78, 0.0), p(0.42, 0.34)],
                trazo,
            ));
        }
        Icono::Reactivar => {
            let puntos: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = -std::f32::consts::PI / 2.0 + 0.65
                        + (std::f32::consts::TAU - 1.3) * (i as f32 / 24.0);
                    p(a.cos() * 0.80, a.sin() * 0.80 + 0.08)
                })
                .collect();
            painter.add(Shape::line(puntos, trazo));
            painter.line_segment([p(0.0, -0.95), p(0.0, -0.18)], trazo);
        }
    }
}

/// Tarjeta con cabecera (icono + título en mayúsculas) y contenido.
fn tarjeta(
    ui: &mut egui::Ui,
    ancho: f32,
    alto: f32,
    titulo: &str,
    icono: Icono,
    color_icono: Color32,
    acento: Option<Color32>,
    contenido: impl FnOnce(&mut egui::Ui),
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho, alto), Sense::hover());
    marco_tarjeta(ui.painter(), rect, acento);
    let interior = rect.shrink2(Vec2::new(18.0, 15.0));
    let mut hijo = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(interior)
            .layout(Layout::top_down(Align::Min)),
    );
    hijo.horizontal(|ui| {
        let (zona, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
        dibujar_icono(ui.painter(), zona.center(), 20.0, icono, color_icono);
        ui.label(
            RichText::new(titulo)
                .size(11.5)
                .strong()
                .color(SUAVE),
        );
    });
    hijo.add_space(4.0);
    let (linea, _) = hijo.allocate_exact_size(Vec2::new(interior.width(), 1.0), Sense::hover());
    hijo.painter()
        .rect_filled(linea, Rounding::same(0.0), alfa(BORDE, 0.8));
    hijo.add_space(9.0);
    contenido(&mut hijo);
}

/// Pastilla pequeña con punto de color y texto.
fn chip(ui: &mut egui::Ui, texto: &str, color: Color32) {
    Frame::none()
        .fill(alfa(color, 0.14))
        .stroke(Stroke::new(1.0_f32, alfa(color, 0.45)))
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(11.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (zona, _) = ui.allocate_exact_size(Vec2::new(9.0, 9.0), Sense::hover());
                ui.painter().circle_filled(zona.center(), 4.0, color);
                ui.label(RichText::new(texto).size(12.0).strong().color(TEXTO));
            });
        });
}

// ---------------------------------------------------------------------------
// Panel del dueño
// ---------------------------------------------------------------------------

/// Acción pedida desde la interfaz; se aplica tras dibujar para no pelear
/// con los préstamos de egui.
#[derive(Clone, Copy)]
enum Accion {
    Pausa,
    PanicoPedir,
    CerrarSesionPedir,
    Reactivar,
    Total(bool),
    Admin(bool),
    Monitor(usize),
    Mano(bool),
    Ojos(bool),
    Idioma(Idioma),
    Confirmar,
    CancelarConfirmacion,
}

/// Panel del dueño: estado, configuración, monitores y registro recientes.
pub struct Panel {
    pub estado: Estado,
    pub config: Config,
    pub monitores: Vec<MonitorInfo>,
    pub registro: Vec<serde_json::Value>,
    /// Clave de la acción esperando confirmación («panico», «total»…).
    pub confirmar: Option<String>,
    /// Idioma actual del panel (de config al abrir; el selector lo cambia
    /// al instante y lo guarda en config). La recarga periódica lo
    /// conserva, así las vistas pueden forzar zh/ja sin tocar la config.
    pub idioma: Idioma,
    /// ¿Hay fuente CJK del sistema? Si no, el panel avisa con el paquete
    /// a instalar; el selector se vería como cuadros.
    pub fuente_cjk_ok: bool,
    /// Posición animada de la mano dentro de la vista previa del panel.
    pub mano_pos: Pos2,
    pub gesto_actual: Gesto,
}

impl Panel {
    /// Crea el panel cargando estado, configuración, monitores y registro
    /// de disco; cualquier error degrada a valores por defecto / sin lectura.
    pub fn nuevo() -> Panel {
        let dir = dir_estado();
        let estado = Estado::cargar(&dir);
        let gesto_actual = Gesto::desde(&estado.gesto).unwrap_or(Gesto::Abierta);
        let config = Config::cargar(&dir.join("config.json"));
        Panel {
            idioma: config.idioma(),
            fuente_cjk_ok: hay_fuente_cjk(),
            config,
            monitores: plataforma::monitores().unwrap_or_default(),
            registro: leer_auditoria(&dir, 40),
            estado,
            confirmar: None,
            mano_pos: Pos2::ZERO,
            gesto_actual,
        }
    }

    /// El mismo panel forzado a un idioma, sin tocar la config guardada.
    /// Es el mecanismo de las vistas JPG en zh/ja (y de cualquier prueba):
    /// la recarga periódica conserva el idioma, así que no se pierde al
    /// dibujar.
    pub fn con_idioma(mut self, idioma: Idioma) -> Panel {
        self.idioma = idioma;
        self
    }

    /// Recarga estado, configuración, monitores y registro desde disco.
    /// Conserva el idioma del panel (el selector ya lo guarda en config al
    /// cambiarlo; conservarlo aquí permite forzar zh/ja en las vistas sin
    /// tocar la config del dueño), la confirmación pendiente y la mano.
    pub fn recargar(&mut self) {
        let dir = dir_estado();
        self.estado = Estado::cargar(&dir);
        self.config = Config::cargar(&dir.join("config.json"));
        if let Ok(monitores) = plataforma::monitores() {
            self.monitores = monitores;
        }
        self.registro = leer_auditoria(&dir, 40);
        self.gesto_actual = Gesto::desde(&self.estado.gesto).unwrap_or(Gesto::Abierta);
    }

    /// Ámbito actual para auditar, como en la CLI.
    fn ambito(&self) -> &'static str {
        if self.estado.total_activo(ahora_unix()) {
            "total"
        } else {
            "ventana"
        }
    }

    /// Guarda el estado, audita la acción del dueño y refresca el registro.
    fn guardar_y_auditar(&mut self, comando: &str, nivel: &str, resultado: &str) {
        let dir = dir_estado();
        let _ = self.estado.guardar(&dir);
        let _ = auditar(
            &dir,
            comando,
            nivel,
            self.ambito(),
            self.estado.admin_activo(ahora_unix()),
            resultado,
        );
        self.registro = leer_auditoria(&dir, 40);
    }

    /// Aplica una acción del dueño (con confirmación en lo peligroso).
    fn aplicar_accion(&mut self, accion: Accion) {
        let ahora = ahora_unix();
        match accion {
            Accion::Idioma(idioma) => {
                // Aplicado sin reiniciar y guardado en config (campo nuevo
                // `Idioma`; el antiguo `idioma_en` queda migrado). Si el
                // guardado fallara, el idioma vale para esta sesión.
                self.idioma = idioma;
                self.config.fijar_idioma(idioma);
                let _ = self.config.guardar(dir_estado().join("config.json"));
            }
            Accion::Pausa => {
                self.estado.pausada = !self.estado.pausada;
                if self.estado.pausada {
                    self.estado.gesto = Gesto::Espera.nombre().to_string();
                    self.guardar_y_auditar("pause", "control", "pausada por el dueño");
                } else {
                    self.guardar_y_auditar("resume", "control", "reanudada por el dueño");
                }
            }
            Accion::PanicoPedir => self.confirmar = Some("panico".to_string()),
            Accion::CerrarSesionPedir => self.confirmar = Some("cerrar_sesion".to_string()),
            Accion::Reactivar => {
                self.estado.desactivada = false;
                self.estado.pausada = false;
                self.guardar_y_auditar("enable", "control", "reactivada por el dueño");
            }
            Accion::Total(true) => self.confirmar = Some("total".to_string()),
            Accion::Total(false) => {
                self.estado.total_hasta = 0.0;
                self.guardar_y_auditar("total", "consola", "control total apagado por el dueño");
            }
            Accion::Admin(true) => self.confirmar = Some("admin".to_string()),
            Accion::Admin(false) => {
                self.estado.admin_hasta = 0.0;
                self.guardar_y_auditar("admin", "consola", "administrador apagado por el dueño");
            }
            Accion::Monitor(indice) => {
                self.estado.monitor = Some(indice);
                self.guardar_y_auditar("monitor", "control", "monitor de trabajo elegido por el dueño");
            }
            Accion::Mano(activa) => {
                self.estado.mano_activa = activa;
                self.guardar_y_auditar(
                    "mano",
                    "control",
                    if activa { "mano visible" } else { "mano oculta" },
                );
            }
            Accion::Ojos(activos) => {
                self.estado.ojos_activos = activos;
                self.guardar_y_auditar(
                    "mano",
                    "control",
                    if activos { "ojos activados" } else { "ojos desactivados" },
                );
            }
            Accion::CancelarConfirmacion => self.confirmar = None,
            Accion::Confirmar => {
                let clave = self.confirmar.take().unwrap_or_default();
                match clave.as_str() {
                    "panico" => {
                        self.estado.panico();
                        self.guardar_y_auditar("panic", "control", "pánico: desactivada");
                    }
                    "total" => {
                        self.estado.total_hasta =
                            ahora + (self.config.total_minutos as f64) * 60.0;
                        self.guardar_y_auditar(
                            "total",
                            "consola",
                            "control total activado por el dueño",
                        );
                    }
                    "admin" => {
                        // El aviso del sistema (UAC / polkit / sudo) lo
                        // acepta/escribe el dueño; ManoSegura nunca ve la
                        // contraseña. Solo si el sistema lo concede se
                        // activa el modo con su caducidad.
                        match crate::plataforma::activar_admin() {
                            Ok(()) => {
                                self.estado.admin_hasta =
                                    ahora + (self.config.admin_minutos as f64) * 60.0;
                                self.guardar_y_auditar(
                                    "admin",
                                    "consola",
                                    "administrador activado por el dueño",
                                );
                            }
                            Err(motivo) => {
                                self.estado.admin_hasta = 0.0;
                                self.guardar_y_auditar(
                                    "admin",
                                    "consola",
                                    &format!("administrador no concedido: {motivo}"),
                                );
                            }
                        }
                    }
                    "cerrar_sesion" => {
                        self.estado.sesion_hasta = 0.0;
                        self.estado.nivel_sesion = None;
                        self.guardar_y_auditar(
                            "sesion",
                            "control",
                            "sesión de confianza cerrada por el dueño",
                        );
                    }
                    _ => {}
                }
            }
        }
        self.gesto_actual = Gesto::desde(&self.estado.gesto).unwrap_or(Gesto::Abierta);
    }

    /// Dibuja todo el panel y aplica las acciones del dueño.
    pub fn dibujar(&mut self, ctx: &egui::Context) {
        aplicar_tema(ctx);
        // Cara CJK preferida para el idioma actual (SC en chino, JP en
        // japonés); idempotente si no cambió el idioma.
        self.fuente_cjk_ok = instalar_fuente_cjk(ctx, self.idioma);
        // Título de ventana en el idioma del panel, también al cambiarlo.
        let id_titulo = Id::new("manosegura_titulo_idioma");
        let titulo_previo = ctx.data_mut(|d| d.get_temp::<Idioma>(id_titulo));
        if titulo_previo != Some(self.idioma) {
            ctx.data_mut(|d| d.insert_temp(id_titulo, self.idioma));
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                t(self.idioma, "titulo_panel").to_string(),
            ));
        }

        // Recarga periódica (la IA escribe el estado desde los comandos),
        // sin quemar CPU: como mucho cada 0,8 s.
        let tiempo = ctx.input(|i| i.time);
        let id_recarga = Id::new("manosegura_ultima_recarga");
        let ultima = ctx.data_mut(|d| d.get_temp::<f64>(id_recarga).unwrap_or(-10.0));
        if tiempo - ultima > 0.8 {
            self.recargar();
            ctx.data_mut(|d| d.insert_temp(id_recarga, tiempo));
        }
        self.gesto_actual = Gesto::desde(&self.estado.gesto).unwrap_or(Gesto::Abierta);

        let mut accion: Option<Accion> = None;
        let mut mano_moviendose = false;

        egui::CentralPanel::default()
            .frame(Frame::none().fill(FONDO))
            .show(ctx, |ui| {
                fondo_pantalla(ui.painter(), ui.max_rect());
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::none()
                            .inner_margin(Margin::symmetric(30.0, 26.0))
                            .show(ui, |ui| {
                                self.cabecera(ui, &mut accion, tiempo);
                                if !self.fuente_cjk_ok {
                                    ui.add_space(14.0);
                                    self.aviso_sin_fuente_cjk(ui);
                                }
                                ui.add_space(14.0);
                                self.fila_chips(ui);
                                ui.add_space(16.0);
                                self.rejilla_tarjetas(ui, &mut accion, &mut mano_moviendose, tiempo);
                                ui.add_space(16.0);
                                self.interruptores(ui, &mut accion);
                                ui.add_space(16.0);
                                self.botones(ui, &mut accion);
                                ui.add_space(16.0);
                                self.registro_reciente(ui);
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(t(self.idioma, "pie_local"))
                                        .size(12.0)
                                        .color(TENUE),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "ManoSegura 3.0 · {}",
                                                plataforma::nombre_sistema()
                                            ))
                                            .size(12.0)
                                            .color(TENUE),
                                        );
                                    });
                                });
                            });
                    });
            });

        if self.confirmar.is_some() {
            self.dibujar_confirmacion(ctx, &mut accion);
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                accion = Some(Accion::CancelarConfirmacion);
            }
        }

        if let Some(accion) = accion {
            self.aplicar_accion(accion);
        }

        // Repintado: continuo solo mientras la mano se mueve; en reposo,
        // un tic suave para cuentas atrás y recarga.
        if mano_moviendose || self.confirmar.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }

    /// Cabecera: marca con mini mano, lema, selector de idioma y pastilla
    /// de estado semántica.
    fn cabecera(&self, ui: &mut egui::Ui, accion: &mut Option<Accion>, tiempo: f64) {
        let idioma = self.idioma;
        ui.horizontal(|ui| {
            // Logo: mini mano sobre placa redondeada con resplandor.
            let (placa, _) = ui.allocate_exact_size(Vec2::new(72.0, 72.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(
                placa.translate(Vec2::new(0.0, 4.0)),
                Rounding::same(20.0),
                alfa(Color32::BLACK, 0.35),
            );
            painter.rect_filled(placa, Rounding::same(20.0), TARJETA_ALTA);
            painter.circle_filled(placa.center(), 30.0, alfa(ACENTO, 0.13));
            painter.rect_stroke(placa, Rounding::same(20.0), Stroke::new(1.0_f32, alfa(ACENTO, 0.45)));
            dibujar_mano(
                painter,
                placa.center() + Vec2::new(0.0, 3.0),
                58.0,
                Gesto::Abierta,
                1.0,
                tiempo,
                Vec2::new(0.35, 0.55),
            );

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(RichText::new("Mano").size(33.0).strong().color(TEXTO));
                    ui.label(RichText::new("Segura").size(33.0).strong().color(ACENTO));
                });
                ui.label(
                    RichText::new(t(idioma, "lema"))
                    .size(13.5)
                    .color(SUAVE),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Pastilla de estado.
                let situacion = self.estado.situacion(ahora_unix());
                let visual = estado_visual(&situacion);
                let color = color_semantico(visual.color);
                Frame::none()
                    .fill(color)
                    .rounding(Rounding::same(999.0))
                    .inner_margin(Margin::symmetric(16.0, 9.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(visual.icono)
                                    .size(13.0)
                                    .strong()
                                    .color(OSCURO),
                            );
                            ui.label(
                                RichText::new(t(idioma, estado_clave(&situacion)))
                                    .size(13.5)
                                    .strong()
                                    .color(OSCURO),
                            );
                        });
                    });
                ui.add_space(12.0);
                // Selector de idioma: Español / English / 简体中文 / 日本語.
                if let Some(nuevo) = selector_idioma(ui, idioma) {
                    *accion = Some(Accion::Idioma(nuevo));
                }
            });
        });
    }

    /// Fila de chips: ámbito, administrador y sesión de un vistazo.
    fn fila_chips(&self, ui: &mut egui::Ui) {
        let idioma = self.idioma;
        let ahora = ahora_unix();
        ui.horizontal_wrapped(|ui| {
            if self.estado.total_activo(ahora) {
                chip(
                    ui,
                    &format!(
                        "{} · {}",
                        t(idioma, "chip_control_total"),
                        formato_cuenta(self.estado.total_hasta - ahora)
                    ),
                    AMBAR,
                );
            } else {
                chip(
                    ui,
                    t(idioma, "chip_confinado"),
                    ACENTO,
                );
            }
            if self.estado.admin_activo(ahora) {
                chip(
                    ui,
                    &format!(
                        "{} · {}",
                        t(idioma, "chip_administrador"),
                        formato_cuenta(self.estado.admin_hasta - ahora)
                    ),
                    VIOLETA,
                );
            } else {
                chip(ui, t(idioma, "chip_sin_admin"), GRIS);
            }
            if self.estado.sesion_hasta > ahora {
                let nivel = self
                    .estado
                    .nivel_sesion
                    .map(|n| nivel_texto(n, idioma))
                    .unwrap_or("—");
                chip(
                    ui,
                    &format!(
                        "{} · {}",
                        t(idioma, "sesion_titulo").replace("{nivel}", nivel),
                        formato_cuenta(self.estado.sesion_hasta - ahora)
                    ),
                    ACENTO,
                );
            } else {
                chip(ui, t(idioma, "permiso_por_accion"), GRIS);
            }
            chip(
                ui,
                &t(idioma, "nivel_maximo_linea")
                    .replace("{nivel}", nivel_texto(self.config.nivel_maximo(), idioma)),
                GRIS,
            );
        });
    }

    /// Aviso claro cuando falta la fuente CJK del sistema: sin ella el
    /// selector y los idiomas chino/japonés se ven como cuadros. Dice el
    /// paquete a instalar según el sistema (ver `idiomas::aviso_fuente_cjk`).
    fn aviso_sin_fuente_cjk(&self, ui: &mut egui::Ui) {
        let (titulo, cuerpo) = aviso_fuente_cjk(self.idioma);
        Frame::none()
            .fill(alfa(AMBAR, 0.10))
            .stroke(Stroke::new(1.0_f32, alfa(AMBAR, 0.55)))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::symmetric(16.0, 12.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (zona, _) =
                        ui.allocate_exact_size(Vec2::new(24.0, 24.0), Sense::hover());
                    dibujar_icono(ui.painter(), zona.center(), 22.0, Icono::Panico, AMBAR);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(titulo).size(14.0).strong().color(AMBAR),
                        );
                        ui.label(RichText::new(cuerpo).size(12.5).color(TEXTO));
                    });
                });
            });
    }

    /// Rejilla de seis tarjetas (3/2/1 columnas según el ancho).
    fn rejilla_tarjetas(
        &mut self,
        ui: &mut egui::Ui,
        accion: &mut Option<Accion>,
        mano_moviendose: &mut bool,
        tiempo: f64,
    ) {
        let hueco = 16.0;
        let ancho_total = ui.available_width();
        let columnas = if ancho_total >= 1040.0 {
            3
        } else if ancho_total >= 700.0 {
            2
        } else {
            1
        };
        let ancho = (ancho_total - hueco * (columnas as f32 - 1.0)) / columnas as f32;
        let alto = 188.0;
        let mut indice = 0usize;
        while indice < 6 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = hueco;
                for _ in 0..columnas {
                    if indice >= 6 {
                        break;
                    }
                    self.tarjeta_indice(ui, indice, ancho, alto, accion, mano_moviendose, tiempo);
                    indice += 1;
                }
            });
            if indice < 6 {
                ui.add_space(hueco);
            }
        }
    }

    /// Una de las seis tarjetas del panel, según su índice.
    fn tarjeta_indice(
        &mut self,
        ui: &mut egui::Ui,
        indice: usize,
        ancho: f32,
        alto: f32,
        accion: &mut Option<Accion>,
        mano_moviendose: &mut bool,
        tiempo: f64,
    ) {
        let idioma = self.idioma;
        let ahora = ahora_unix();
        match indice {
            0 => {
                // Monitor de trabajo con selector.
                let titulo = t(idioma, "monitor_titulo");
                tarjeta(ui, ancho, alto, titulo, Icono::Monitor, ACENTO, None, |ui| {
                    if self.monitores.is_empty() {
                        ui.label(
                            RichText::new(t(idioma, "sin_lectura"))
                                .size(19.0)
                                .strong()
                                .color(AMBAR),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t(idioma, "sin_monitores"))
                            .size(12.5)
                            .color(SUAVE),
                        );
                        return;
                    }
                    let elegido = self
                        .estado
                        .monitor
                        .unwrap_or(0)
                        .min(self.monitores.len() - 1);
                    let monitor = &self.monitores[elegido];
                    ui.label(
                        RichText::new(recortar(&monitor.nombre, 30))
                            .size(18.0)
                            .strong()
                            .color(TEXTO),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{} × {} · ({}, {}){}",
                            monitor.bounds.w,
                            monitor.bounds.h,
                            monitor.bounds.x,
                            monitor.bounds.y,
                            if monitor.primario {
                                t(idioma, "principal_sufijo")
                            } else {
                                ""
                            }
                        ))
                        .size(12.5)
                        .color(SUAVE),
                    );
                    ui.add_space(8.0);
                    let mut seleccionado = elegido;
                    egui::ComboBox::from_id_salt("selector_monitor")
                        .selected_text(format!("{} · {}", elegido + 1, monitor.nombre))
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for (i, m) in self.monitores.iter().enumerate() {
                                ui.selectable_value(
                                    &mut seleccionado,
                                    i,
                                    format!("{} · {} — {}×{}", i + 1, m.nombre, m.bounds.w, m.bounds.h),
                                );
                            }
                        });
                    if seleccionado != elegido {
                        *accion = Some(Accion::Monitor(seleccionado));
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t(idioma, "otro_monitor_libre"))
                        .size(12.0)
                        .color(TENUE),
                    );
                });
            }
            1 => {
                // Ventana autorizada.
                let titulo = t(idioma, "ventana_titulo");
                tarjeta(ui, ancho, alto, titulo, Icono::Ventana, ACENTO, None, |ui| {
                    if self.estado.ventana_titulo.is_empty() {
                        ui.label(
                            RichText::new(t(idioma, "sin_ventana"))
                                .size(18.0)
                                .strong()
                                .color(TEXTO),
                        );
                        ui.label(
                            RichText::new(t(idioma, "ia_pedira_permiso_ventana"))
                            .size(12.5)
                            .color(SUAVE),
                        );
                    } else {
                        ui.add(
                            Label::new(
                                RichText::new(&self.estado.ventana_titulo)
                                    .size(17.0)
                                    .strong()
                                    .color(TEXTO),
                            )
                            .truncate(),
                        );
                        if let Some(r) = self.estado.ventana_rect {
                            ui.label(
                                RichText::new(format!(
                                    "({}, {}) · {} × {} px",
                                    r.x, r.y, r.w, r.h
                                ))
                                .size(12.5)
                                .color(SUAVE),
                            );
                        }
                    }
                    ui.add_space(8.0);
                    mini_ventana(ui, idioma);
                    ui.add_space(6.0);
                    if self.estado.total_activo(ahora) {
                        ui.label(
                            RichText::new(t(idioma, "control_total_fuera"))
                            .size(12.0)
                            .strong()
                            .color(AMBAR),
                        );
                    } else {
                        ui.label(
                            RichText::new(t(idioma, "solo_esta_ventana"))
                            .size(12.0)
                            .color(TENUE),
                        );
                    }
                });
            }
            2 => {
                // Nivel y sesión con cuenta atrás.
                let titulo = t(idioma, "nivel_sesion_titulo");
                tarjeta(ui, ancho, alto, titulo, Icono::Candado, ACENTO, None, |ui| {
                    if self.estado.sesion_hasta > ahora {
                        let nivel = self
                            .estado
                            .nivel_sesion
                            .map(|n| nivel_texto(n, idioma))
                            .unwrap_or("—");
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t(idioma, "sesion_titulo").replace("{nivel}", nivel))
                                    .size(18.0)
                                    .strong()
                                    .color(TEXTO),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(formato_cuenta(
                                        self.estado.sesion_hasta - ahora,
                                    ))
                                    .size(18.0)
                                    .strong()
                                    .monospace()
                                    .color(ACENTO),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        let total = (self.config.sesion_minutos as f64 * 60.0).max(1.0);
                        let fraccion =
                            ((self.estado.sesion_hasta - ahora) / total).clamp(0.0, 1.0) as f32;
                        barra_progreso(ui, fraccion, ACENTO);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(t(idioma, "sesion_caduca_info"))
                            .size(12.5)
                            .color(SUAVE),
                        );
                    } else {
                        ui.label(
                            RichText::new(t(idioma, "permiso_por_accion"))
                                .size(18.0)
                                .strong()
                                .color(TEXTO),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t(idioma, "sin_sesion_info"))
                            .size(12.5)
                            .color(SUAVE),
                        );
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{}{}",
                            t(idioma, "nivel_maximo_linea")
                                .replace("{nivel}", nivel_texto(self.config.nivel_maximo(), idioma)),
                            if self.config.solo_lectura {
                                t(idioma, "solo_lectura_sufijo")
                            } else {
                                ""
                            }
                        ))
                        .size(12.0)
                        .color(TENUE),
                    );
                });
            }
            3 => {
                // Mano y ojos de la IA.
                let titulo = t(idioma, "mano_ojos_titulo");
                tarjeta(ui, ancho, alto, titulo, Icono::Ojo, ACENTO, None, |ui| {
                    ui.horizontal(|ui| {
                        let mut mano = self.estado.mano_activa;
                        if ui
                            .checkbox(
                                &mut mano,
                                RichText::new(t(idioma, "mano_guante")).size(13.5),
                            )
                            .changed()
                        {
                            *accion = Some(Accion::Mano(mano));
                        }
                        let mut ojos = self.estado.ojos_activos;
                        if ui
                            .checkbox(
                                &mut ojos,
                                RichText::new(t(idioma, "ojos")).size(13.5),
                            )
                            .changed()
                        {
                            *accion = Some(Accion::Ojos(ojos));
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            t(idioma, "gesto_actual")
                                .replace("{gesto}", nombre_gesto(idioma, self.gesto_actual)),
                        )
                        .size(13.5)
                        .strong()
                        .color(TEXTO),
                    );
                    ui.add(
                        Label::new(
                            RichText::new(t(idioma, "mirando_linea").replace(
                                "{valor}",
                                &if self.estado.mirando.is_empty() {
                                    t(idioma, "nada_ahora").to_string()
                                } else {
                                    traducir_dato_conocido(idioma, &self.estado.mirando)
                                },
                            ))
                            .size(12.5)
                            .color(SUAVE),
                        )
                        .truncate(),
                    );
                    ui.add(
                        Label::new(
                            RichText::new(
                                t(idioma, "ultima_accion_linea")
                                    .replace(
                                        "{valor}",
                                        if self.estado.ultima_accion.is_empty() {
                                            "—"
                                        } else {
                                            &self.estado.ultima_accion
                                        },
                                    )
                                    .replace("{x}", &self.estado.mano_x.to_string())
                                    .replace("{y}", &self.estado.mano_y.to_string()),
                            )
                            .size(12.0)
                            .color(TENUE),
                        )
                        .truncate(),
                    );
                });
            }
            4 => {
                // Ahorro de tokens.
                let titulo = t(idioma, "ahorro_titulo");
                tarjeta(ui, ancho, alto, titulo, Icono::Ahorro, ACENTO, None, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(formato_bytes(self.estado.ahorro_bytes_total, idioma))
                                .size(27.0)
                                .strong()
                                .color(ACENTO),
                        );
                        ui.label(
                            RichText::new(t(idioma, "ahorrados"))
                                .size(13.0)
                                .color(SUAVE),
                        );
                    });
                    ui.label(
                        RichText::new(t(idioma, "ahorro_frente"))
                        .size(12.5)
                        .color(SUAVE),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        chip(
                            ui,
                            &t(idioma, "capturas_chip")
                                .replace("{n}", &self.estado.capturas.to_string()),
                            GRIS,
                        );
                        if !self.estado.ultimo_hash.is_empty() {
                            chip(
                                ui,
                                &format!(
                                    "hash {}",
                                    recortar(&self.estado.ultimo_hash, 10)
                                ),
                                GRIS,
                            );
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t(idioma, "eco_linea"))
                            .size(12.0)
                            .monospace()
                            .color(TENUE),
                    );
                });
            }
            _ => {
                // Lo que ve la IA: mini escena esquemática con la mano animada.
                let titulo = t(idioma, "lo_que_ve_titulo");
                tarjeta(ui, ancho, alto, titulo, Icono::Vista, ACENTO, None, |ui| {
                    self.escena_vista(ui, mano_moviendose, tiempo);
                });
            }
        }
    }

    /// Mini escena de la ventana autorizada con la mano animada hacia el
    /// punto de acción. Es un esquema, etiquetado como vista previa cuando
    /// aún no hay captura real.
    fn escena_vista(&mut self, ui: &mut egui::Ui, mano_moviendose: &mut bool, tiempo: f64) {
        let idioma = self.idioma;
        let alto = (ui.available_height() - 4.0).max(86.0);
        let (escena, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), alto), Sense::hover());
        let painter = ui.painter().clone();

        // Ventana simulada.
        let ventana = escena.shrink2(Vec2::new(4.0, 2.0));
        painter.rect_filled(ventana, Rounding::same(10.0), FONDO_ALTO);
        painter.rect_stroke(ventana, Rounding::same(10.0), Stroke::new(1.0_f32, BORDE));
        let barra = egui::Rect::from_min_max(
            ventana.min,
            Pos2::new(ventana.right(), ventana.top() + 24.0),
        );
        painter.rect_filled(
            barra,
            Rounding {
                nw: 10.0,
                ne: 10.0,
                sw: 0.0,
                se: 0.0,
            },
            TARJETA_ALTA,
        );
        let titulo = if self.estado.ventana_titulo.is_empty() {
            t(idioma, "ventana_autorizada").to_string()
        } else {
            recortar(&self.estado.ventana_titulo, 34)
        };
        painter.text(
            Pos2::new(ventana.left() + 10.0, barra.center().y),
            Align2::LEFT_CENTER,
            titulo,
            FontId::proportional(11.0),
            SUAVE,
        );
        painter.text(
            Pos2::new(ventana.right() - 10.0, barra.center().y),
            Align2::RIGHT_CENTER,
            "—  ▢  ✕",
            FontId::proportional(11.0),
            TENUE,
        );
        // Barra lateral y líneas de contenido esquemáticas.
        let lateral = egui::Rect::from_min_max(
            Pos2::new(ventana.left() + 8.0, barra.bottom() + 8.0),
            Pos2::new(ventana.left() + ventana.width() * 0.24, ventana.bottom() - 8.0),
        );
        painter.rect_filled(lateral, Rounding::same(6.0), alfa(TEXTO, 0.05));
        for i in 0..4 {
            let y = lateral.top() + 10.0 + i as f32 * 16.0;
            if y > lateral.bottom() - 6.0 {
                break;
            }
            painter.rect_filled(
                egui::Rect::from_min_max(
                    Pos2::new(lateral.left() + 8.0, y),
                    Pos2::new(lateral.right() - 8.0 - (i % 2) as f32 * 14.0, y + 6.0),
                ),
                Rounding::same(3.0),
                alfa(TEXTO, 0.16),
            );
        }
        let contenido_x = lateral.right() + 12.0;
        for i in 0..5 {
            let y = barra.bottom() + 12.0 + i as f32 * 15.0;
            if y > ventana.bottom() - 10.0 {
                break;
            }
            let ancho_linea = (ventana.right() - 14.0 - contenido_x)
                * [0.92, 0.78, 0.86, 0.55, 0.70][i];
            painter.rect_filled(
                egui::Rect::from_min_max(
                    Pos2::new(contenido_x, y),
                    Pos2::new(contenido_x + ancho_linea, y + 6.0),
                ),
                Rounding::same(3.0),
                alfa(TEXTO, 0.13),
            );
        }

        // Punto de acción normalizado dentro del monitor de trabajo.
        let (mut nx, mut ny) = (0.66_f32, 0.54_f32);
        if self.estado.mano_x != 0 || self.estado.mano_y != 0 {
            if let Some(monitor) = self
                .estado
                .monitor
                .and_then(|i| self.monitores.get(i))
                .or_else(|| self.monitores.first())
            {
                let b = monitor.bounds;
                if b.w > 0 && b.h > 0 {
                    nx = ((self.estado.mano_x - b.x) as f32 / b.w as f32).clamp(0.08, 0.92);
                    ny = ((self.estado.mano_y - b.y) as f32 / b.h as f32).clamp(0.18, 0.90);
                }
            }
        }
        let punto = Pos2::new(
            ventana.left() + ventana.width() * nx,
            ventana.top() + ventana.height() * ny,
        );
        // Elemento resaltado en el punto de acción.
        let elemento = egui::Rect::from_center_size(punto, Vec2::new(74.0, 24.0));
        painter.rect_filled(elemento, Rounding::same(7.0), alfa(ACENTO, 0.16));
        painter.rect_stroke(elemento, Rounding::same(7.0), Stroke::new(1.2_f32, alfa(ACENTO, 0.8)));
        painter.circle_filled(punto, 3.0, ACENTO);

        // Etiqueta honesta: esquema, no captura real.
        let hay_captura = self.estado.capturas > 0 && !self.estado.ultimo_hash.is_empty();
        let etiqueta = if hay_captura {
            t(idioma, "escena_ultima")
        } else {
            t(idioma, "vista_previa_sin_captura")
        };
        let fuente = FontId::proportional(9.5);
        let ancho_etiqueta = painter
            .layout_no_wrap(etiqueta.to_string(), fuente.clone(), TEXTO)
            .size()
            .x
            + 16.0;
        let caja_etiqueta = egui::Rect::from_min_size(
            Pos2::new(ventana.left() + 8.0, ventana.bottom() - 24.0),
            Vec2::new(ancho_etiqueta, 17.0),
        );
        painter.rect_filled(caja_etiqueta, Rounding::same(999.0), alfa(FONDO, 0.82));
        painter.rect_stroke(
            caja_etiqueta,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, alfa(AMBAR, 0.55)),
        );
        painter.text(
            caja_etiqueta.center(),
            Align2::CENTER_CENTER,
            etiqueta,
            fuente,
            AMBAR,
        );

        // Mano animada: viaja desde arriba hacia el punto, sin taparlo.
        let objetivo = punto + Vec2::new(0.0, -42.0);
        if self.mano_pos == Pos2::ZERO {
            self.mano_pos = objetivo + Vec2::new(-70.0, -46.0);
        }
        let dt = ui.ctx().input(|i| i.stable_dt).clamp(0.001, 0.05);
        let factor = 1.0 - (-dt * 5.5).exp();
        self.mano_pos += (objetivo - self.mano_pos) * factor;
        if (objetivo - self.mano_pos).length() > 0.7 {
            *mano_moviendose = true;
        }

        if self.estado.desactivada {
            painter.text(
                ventana.center(),
                Align2::CENTER_CENTER,
                t(idioma, "estado_desactivada"),
                FontId::proportional(15.0),
                ROJO,
            );
        } else if !self.estado.mano_activa {
            painter.circle_stroke(
                self.mano_pos,
                26.0,
                Stroke::new(1.4_f32, alfa(GRIS, 0.8)),
            );
            painter.text(
                self.mano_pos + Vec2::new(0.0, 40.0),
                Align2::CENTER_CENTER,
                t(idioma, "mano_oculta"),
                FontId::proportional(11.5),
                SUAVE,
            );
        } else {
            let gesto = if self.estado.pausada {
                Gesto::Espera
            } else {
                self.gesto_actual
            };
            let mirada = if self.estado.ojos_activos {
                (punto - self.mano_pos).normalized()
            } else {
                Vec2::ZERO
            };
            dibujar_mano(&painter, self.mano_pos, 76.0, gesto, 0.97, tiempo, mirada);
            if !self.estado.ojos_activos {
                painter.text(
                    Pos2::new(ventana.right() - 10.0, ventana.bottom() - 15.0),
                    Align2::RIGHT_CENTER,
                    t(idioma, "ojos_desactivados"),
                    FontId::proportional(10.5),
                    TENUE,
                );
            }
        }
    }
}

/// Selector de idioma del panel: desplegable con los nombres en su
/// propio idioma (Español, English, 简体中文, 日本語). Devuelve el nuevo
/// idioma si el dueño elige otro; se aplica sin reiniciar y se guarda en
/// config (ver `Accion::Idioma`).
fn selector_idioma(ui: &mut egui::Ui, idioma: Idioma) -> Option<Idioma> {
    let mut seleccionado = idioma;
    let respuesta = egui::ComboBox::from_id_salt("selector_idioma")
        .selected_text(RichText::new(idioma.nombre_nativo()).size(13.5).strong())
        .width(158.0)
        .show_ui(ui, |ui| {
            for opcion in Idioma::TODOS {
                ui.selectable_value(&mut seleccionado, opcion, opcion.nombre_nativo());
            }
        })
        .response
        .on_hover_text(t(idioma, "idioma_etiqueta"));
    let _ = respuesta;
    if seleccionado != idioma {
        Some(seleccionado)
    } else {
        None
    }
}

/// Mini ventana esquemática con botones — ▢ ✕ a la derecha.
fn mini_ventana(ui: &mut egui::Ui, idioma: Idioma) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(8.0), FONDO_ALTO);
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, alfa(ACENTO, 0.5)));
    let barra = egui::Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 17.0));
    painter.rect_filled(
        barra,
        Rounding {
            nw: 8.0,
            ne: 8.0,
            sw: 0.0,
            se: 0.0,
        },
        TARJETA_ALTA,
    );
    painter.text(
        Pos2::new(rect.right() - 8.0, barra.center().y),
        Align2::RIGHT_CENTER,
        "—  ▢  ✕",
        FontId::proportional(10.0),
        TENUE,
    );
    // Zona autorizada resaltada dentro de la mini ventana.
    let zona = egui::Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, barra.bottom() + 6.0),
        Pos2::new(rect.right() - 10.0, rect.bottom() - 6.0),
    );
    painter.rect_filled(zona, Rounding::same(5.0), alfa(ACENTO, 0.10));
    painter.rect_stroke(zona, Rounding::same(5.0), Stroke::new(1.0_f32, alfa(ACENTO, 0.55)));
    painter.text(
        zona.center(),
        Align2::CENTER_CENTER,
        t(idioma, "zona_autorizada"),
        FontId::proportional(10.5),
        alfa(ACENTO, 0.9),
    );
}

/// Barra de progreso redondeada.
fn barra_progreso(ui: &mut egui::Ui, fraccion: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(999.0), alfa(TEXTO, 0.10));
    if fraccion > 0.0 {
        let relleno = egui::Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * fraccion).max(9.0), rect.height()),
        );
        painter.rect_filled(relleno, Rounding::same(999.0), color);
    }
}

impl Panel {
    /// Interruptores grandes del dueño: control total y administrador.
    fn interruptores(&mut self, ui: &mut egui::Ui, accion: &mut Option<Accion>) {
        let idioma = self.idioma;
        let ahora = ahora_unix();
        let hueco = 16.0;
        let ancho_total = ui.available_width();
        let columnas = if ancho_total >= 760.0 { 2 } else { 1 };
        let ancho = (ancho_total - hueco * (columnas as f32 - 1.0)) / columnas as f32;
        let alto = 160.0;

        let total_activo = self.estado.total_activo(ahora);
        let admin_activo = self.estado.admin_activo(ahora);

        let dibujar_uno = |ui: &mut egui::Ui, es_total: bool, accion: &mut Option<Accion>| {
            let (titulo, descripcion, icono, color, activo, hasta, minutos) = if es_total {
                (
                    t(idioma, "control_total"),
                    t(idioma, "control_total_desc"),
                    Icono::Globo,
                    AMBAR,
                    total_activo,
                    self.estado.total_hasta,
                    self.config.total_minutos as f64,
                )
            } else {
                (
                    t(idioma, "administrador"),
                    t(idioma, "administrador_desc"),
                    Icono::Escudo,
                    VIOLETA,
                    admin_activo,
                    self.estado.admin_hasta,
                    self.config.admin_minutos as f64,
                )
            };
            tarjeta(
                ui,
                ancho,
                alto,
                &titulo.to_uppercase(),
                icono,
                color,
                if activo { Some(color) } else { None },
                |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ancho - 128.0).max(180.0));
                            ui.label(
                                RichText::new(titulo).size(18.0).strong().color(TEXTO),
                            );
                            ui.add_space(2.0);
                            ui.label(RichText::new(descripcion).size(12.5).color(SUAVE));
                            ui.add_space(7.0);
                            if activo {
                                ui.label(
                                    RichText::new(
                                        t(idioma, "activo_caduca").replace(
                                            "{tiempo}",
                                            &formato_cuenta(hasta - ahora),
                                        ),
                                    )
                                    .size(12.5)
                                    .strong()
                                    .color(color),
                                );
                            } else {
                                ui.label(
                                    RichText::new(t(idioma, "apagado_se_activa").replace(
                                        "{minutos}",
                                        &format!("{minutos:.0}"),
                                    ))
                                    .size(12.5)
                                    .color(TENUE),
                                );
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if interruptor(ui, activo, color) {
                                *accion = Some(if es_total {
                                    Accion::Total(!activo)
                                } else {
                                    Accion::Admin(!activo)
                                });
                            }
                        });
                    });
                },
            );
        };

        if columnas == 2 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = hueco;
                dibujar_uno(ui, true, accion);
                dibujar_uno(ui, false, accion);
            });
        } else {
            dibujar_uno(ui, true, accion);
            ui.add_space(hueco);
            dibujar_uno(ui, false, accion);
        }
    }

    /// Botones grandes: Pausar/Reanudar, PÁNICO, Cerrar sesión, Reactivar.
    fn botones(&self, ui: &mut egui::Ui, accion: &mut Option<Accion>) {
        let idioma = self.idioma;
        let hueco = 16.0;
        let ancho_total = ui.available_width();
        let columnas = if ancho_total >= 860.0 { 4 } else { 2 };
        let ancho = (ancho_total - hueco * (columnas as f32 - 1.0)) / columnas as f32;

        let (texto_pausa, icono_pausa, color_pausa) = if self.estado.pausada {
            (t(idioma, "reanudar"), Icono::Play, ACENTO)
        } else {
            (t(idioma, "pausar"), Icono::Pausa, AMBAR)
        };
        let definiciones: [(&str, Icono, Color32, Color32, Accion); 4] = [
            (texto_pausa, icono_pausa, color_pausa, OSCURO, Accion::Pausa),
            (t(idioma, "panico_boton"), Icono::Panico, ROJO, TEXTO, Accion::PanicoPedir),
            (
                t(idioma, "cerrar_sesion_boton"),
                Icono::CerrarSesion,
                TARJETA_ALTA,
                TEXTO,
                Accion::CerrarSesionPedir,
            ),
            (
                t(idioma, "reactivar"),
                Icono::Reactivar,
                ACENTO,
                OSCURO,
                Accion::Reactivar,
            ),
        ];

        let mut indice = 0usize;
        while indice < definiciones.len() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = hueco;
                for _ in 0..columnas {
                    if indice >= definiciones.len() {
                        break;
                    }
                    let (texto, icono, relleno, color_texto, acc) = definiciones[indice];
                    // Reactivar se atenúa si ya está activa; pánico siempre vivo.
                    let atenuado = matches!(acc, Accion::Reactivar)
                        && !self.estado.desactivada
                        && !self.estado.pausada;
                    if boton_grande(ui, ancho, texto, icono, relleno, color_texto, atenuado) {
                        *accion = Some(acc);
                    }
                    indice += 1;
                }
            });
            if indice < definiciones.len() {
                ui.add_space(hueco);
            }
        }
    }

    /// Registro reciente de auditoría con iconos de texto por acción.
    fn registro_reciente(&self, ui: &mut egui::Ui) {
        let idioma = self.idioma;
        let ancho = ui.available_width();
        tarjeta(
            ui,
            ancho,
            252.0,
            t(idioma, "registro_titulo"),
            Icono::Registro,
            ACENTO,
            None,
            |ui| {
                if self.registro.is_empty() {
                    ui.label(
                        RichText::new(t(idioma, "registro_vacio"))
                        .size(13.0)
                        .color(SUAVE),
                    );
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(178.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Lo más reciente primero.
                        for (fila, entrada) in self.registro.iter().rev().take(30).enumerate() {
                            let accion_txt =
                                campo_texto(entrada, &["accion", "comando", "cmd"]);
                            let nivel = campo_texto(entrada, &["nivel"]);
                            let detalle =
                                campo_texto(entrada, &["detalle", "descripcion", "resultado"]);
                            let resultado = campo_texto(entrada, &["resultado", "estado"]);
                            let ambito = campo_texto(entrada, &["ambito"]);
                            let admin = entrada
                                .get("admin")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let color_resultado = if resultado.contains("ok")
                                || resultado.contains("activado")
                                || resultado.contains("elegido")
                            {
                                ACENTO
                            } else if resultado.contains("cancel")
                                || resultado.contains("bloque")
                                || resultado.contains("pánico")
                                || resultado.contains("panico")
                            {
                                ROJO
                            } else {
                                SUAVE
                            };
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 30.0),
                                Sense::hover(),
                            );
                            if fila % 2 == 0 {
                                ui.painter().rect_filled(
                                    rect,
                                    Rounding::same(8.0),
                                    alfa(TEXTO, 0.035),
                                );
                            }
                            let mut hijo = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(rect.shrink2(Vec2::new(10.0, 2.0)))
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            hijo.label(
                                RichText::new(icono_accion(&accion_txt))
                                    .size(14.0)
                                    .monospace()
                                    .color(ACENTO),
                            );
                            hijo.label(
                                RichText::new(campo_hora(entrada, idioma))
                                    .size(12.0)
                                    .monospace()
                                    .color(TENUE),
                            );
                            if !nivel.is_empty() {
                                // Nivel en el idioma del panel; lo demás, tal cual.
                                let nivel = match nivel.as_str() {
                                    "ver" => t(idioma, "nivel_ver"),
                                    "control" => t(idioma, "nivel_control"),
                                    "consola" => t(idioma, "nivel_consola"),
                                    otro => otro,
                                };
                                hijo.label(
                                    RichText::new(format!("[{nivel}]"))
                                        .size(12.0)
                                        .monospace()
                                        .color(SUAVE),
                                );
                            }
                            hijo.label(
                                RichText::new(if accion_txt.is_empty() {
                                    "—".to_string()
                                } else {
                                    accion_txt.clone()
                                })
                                .size(13.0)
                                .strong()
                                .color(TEXTO),
                            );
                            if ambito == "total" {
                                chip(&mut hijo, t(idioma, "registro_total"), AMBAR);
                            }
                            if admin {
                                chip(&mut hijo, t(idioma, "registro_admin"), VIOLETA);
                            }
                            hijo.add(
                                Label::new(
                                    RichText::new(recortar(&traducir_dato_conocido(idioma, &detalle), 72))
                                        .size(12.5)
                                        .color(SUAVE),
                                )
                                .truncate(),
                            );
                            if !resultado.is_empty() && resultado != detalle {
                                hijo.with_layout(
                                    Layout::right_to_left(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(recortar(&traducir_dato_conocido(idioma, &resultado), 34))
                                                .size(12.0)
                                                .strong()
                                                .color(color_resultado),
                                        );
                                    },
                                );
                            }
                        }
                    });
            },
        );
    }

    /// Diálogo de confirmación para pánico, control total, administrador y
    /// cierre de sesión.
    fn dibujar_confirmacion(&self, ctx: &egui::Context, accion: &mut Option<Accion>) {
        let idioma = self.idioma;
        let clave = self.confirmar.as_deref().unwrap_or("");
        let (titulo, cuerpo, icono, color, texto_confirmar) = match clave {
            "panico" => (
                t(idioma, "panico_titulo"),
                t(idioma, "panico_cuerpo"),
                Icono::Panico,
                ROJO,
                t(idioma, "si_desactivar"),
            ),
            "total" => (
                t(idioma, "total_titulo"),
                t(idioma, "total_cuerpo"),
                Icono::Globo,
                AMBAR,
                t(idioma, "si_activar"),
            ),
            "admin" => (
                t(idioma, "admin_titulo"),
                t(idioma, "admin_cuerpo"),
                Icono::Escudo,
                VIOLETA,
                t(idioma, "si_activar"),
            ),
            _ => (
                t(idioma, "cerrar_sesion_titulo"),
                t(idioma, "cerrar_sesion_cuerpo"),
                Icono::CerrarSesion,
                GRIS,
                t(idioma, "si_cerrar"),
            ),
        };
        let minutos = match clave {
            "total" => Some(self.config.total_minutos as f64),
            "admin" => Some(self.config.admin_minutos as f64),
            _ => None,
        };

        // Velo oscuro tras el diálogo.
        let pantalla = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::new("manosegura_velo"),
        ))
        .rect_filled(pantalla, Rounding::same(0.0), alfa(Color32::BLACK, 0.62));

        egui::Window::new("manosegura_confirmacion")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(470.0)
            .frame(
                Frame::none()
                    .fill(TARJETA)
                    .stroke(Stroke::new(1.0_f32, alfa(color, 0.55)))
                    .rounding(Rounding::same(20.0))
                    .inner_margin(Margin::same(24.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (zona, _) =
                        ui.allocate_exact_size(Vec2::new(52.0, 52.0), Sense::hover());
                    ui.painter().circle_filled(zona.center(), 26.0, alfa(color, 0.16));
                    ui.painter()
                        .circle_stroke(zona.center(), 26.0, Stroke::new(1.2_f32, alfa(color, 0.6)));
                    dibujar_icono(ui.painter(), zona.center(), 28.0, icono, color);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(titulo).size(20.0).strong().color(TEXTO));
                        if let Some(minutos) = minutos {
                            ui.label(
                                RichText::new(t(idioma, "caducara_en").replace(
                                    "{minutos}",
                                    &format!("{minutos:.0}"),
                                ))
                                .size(12.5)
                                .strong()
                                .color(color),
                            );
                        }
                    });
                });
                ui.add_space(12.0);
                ui.label(RichText::new(cuerpo).size(14.0).color(SUAVE));
                ui.add_space(20.0);
                let hueco = 12.0;
                let ancho_boton = (ui.available_width() - hueco) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = hueco;
                    if boton_grande(
                        ui,
                        ancho_boton,
                        t(idioma, "cancelar"),
                        Icono::CerrarSesion,
                        TARJETA_ALTA,
                        TEXTO,
                        false,
                    ) {
                        *accion = Some(Accion::CancelarConfirmacion);
                    }
                    let color_texto = if color == ROJO { TEXTO } else { OSCURO };
                    if boton_grande(ui, ancho_boton, texto_confirmar, icono, color, color_texto, false)
                    {
                        *accion = Some(Accion::Confirmar);
                    }
                });
            });
    }
}

/// Interruptor grande tipo iOS, con el color semántico del modo.
fn interruptor(ui: &mut egui::Ui, activo: bool, color: Color32) -> bool {
    let (rect, respuesta) = ui.allocate_exact_size(Vec2::new(66.0, 38.0), Sense::click());
    let painter = ui.painter();
    let pista = if activo {
        color
    } else if respuesta.hovered() {
        Color32::from_rgb(0x33, 0x44, 0x59)
    } else {
        Color32::from_rgb(0x2A, 0x38, 0x4A)
    };
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 2.0)),
        Rounding::same(999.0),
        alfa(Color32::BLACK, 0.35),
    );
    painter.rect_filled(rect, Rounding::same(999.0), pista);
    if activo {
        painter.rect_stroke(rect, Rounding::same(999.0), Stroke::new(1.0_f32, alfa(TEXTO, 0.35)));
    }
    let radio = 15.0;
    let centro_x = if activo {
        rect.right() - radio - 4.0
    } else {
        rect.left() + radio + 4.0
    };
    let centro = Pos2::new(centro_x, rect.center().y);
    painter.circle_filled(
        centro + Vec2::new(0.0, 1.5),
        radio,
        alfa(Color32::BLACK, 0.30),
    );
    painter.circle_filled(centro, radio, TEXTO);
    painter.circle_filled(
        centro + Vec2::new(-4.0, -5.0),
        5.0,
        alfa(Color32::WHITE, 0.7),
    );
    respuesta.clicked()
}

/// Botón grande con icono vectorial, sombra y estados hover/pulsado.
fn boton_grande(
    ui: &mut egui::Ui,
    ancho: f32,
    texto: &str,
    icono: Icono,
    relleno: Color32,
    color_texto: Color32,
    atenuado: bool,
) -> bool {
    let (rect, respuesta) = ui.allocate_exact_size(Vec2::new(ancho, 58.0), Sense::click());
    let painter = ui.painter();
    let desplazamiento = if respuesta.is_pointer_button_down_on() {
        Vec2::new(0.0, 1.5)
    } else {
        Vec2::ZERO
    };
    let cuerpo = rect.translate(desplazamiento);
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 5.0)),
        Rounding::same(15.0),
        alfa(Color32::BLACK, 0.38),
    );
    let relleno = if atenuado { alfa(relleno, 0.45) } else { relleno };
    painter.rect_filled(cuerpo, Rounding::same(15.0), relleno);
    // Brillo superior y borde.
    painter.rect_filled(
        egui::Rect::from_min_max(cuerpo.min, Pos2::new(cuerpo.right(), cuerpo.top() + 22.0)),
        Rounding {
            nw: 15.0,
            ne: 15.0,
            sw: 0.0,
            se: 0.0,
        },
        alfa(TEXTO, 0.10),
    );
    painter.rect_stroke(
        cuerpo,
        Rounding::same(15.0),
        Stroke::new(
            1.0_f32,
            if respuesta.hovered() {
                alfa(TEXTO, 0.55)
            } else {
                alfa(TEXTO, 0.16)
            },
        ),
    );
    if respuesta.hovered() && !atenuado {
        painter.rect_filled(cuerpo, Rounding::same(15.0), alfa(TEXTO, 0.07));
    }
    let color_texto = if atenuado { alfa(color_texto, 0.65) } else { color_texto };
    let fuente = FontId::proportional(16.5);
    let ancho_texto = painter
        .layout_no_wrap(texto.to_string(), fuente.clone(), color_texto)
        .size()
        .x;
    let centro = cuerpo.center();
    dibujar_icono(
        painter,
        Pos2::new(centro.x - ancho_texto / 2.0 - 20.0, centro.y),
        22.0,
        icono,
        color_texto,
    );
    painter.text(
        Pos2::new(centro.x + 14.0, centro.y),
        Align2::CENTER_CENTER,
        texto,
        fuente,
        color_texto,
    );
    respuesta.clicked()
}

// ---------------------------------------------------------------------------
// Vistas para JPG: escena de gestos y portada
// ---------------------------------------------------------------------------

/// Pantalla completa con los ocho gestos visibles en tarjetas
/// (para generar la vista JPG de gestos), en el idioma pedido.
pub fn dibujar_escena_gestos(ctx: &egui::Context, idioma: Idioma) {
    aplicar_tema(ctx);
    instalar_fuente_cjk(ctx, idioma);
    let tiempo = ctx.input(|i| i.time);
    egui::CentralPanel::default()
        .frame(Frame::none().fill(FONDO))
        .show(ctx, |ui| {
            fondo_pantalla(ui.painter(), ui.max_rect());
            Frame::none()
                .inner_margin(Margin::symmetric(36.0, 28.0))
                .show(ui, |ui| {
                    // Cabecera de la escena.
                    ui.horizontal(|ui| {
                        let (placa, _) =
                            ui.allocate_exact_size(Vec2::new(58.0, 58.0), Sense::hover());
                        ui.painter().rect_filled(placa, Rounding::same(16.0), TARJETA_ALTA);
                        ui.painter().rect_stroke(
                            placa,
                            Rounding::same(16.0),
                            Stroke::new(1.0_f32, alfa(ACENTO, 0.45)),
                        );
                        dibujar_mano(
                            ui.painter(),
                            placa.center() + Vec2::new(0.0, 2.0),
                            46.0,
                            Gesto::Abierta,
                            1.0,
                            tiempo,
                            Vec2::new(0.3, 0.5),
                        );
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.label(
                                    RichText::new("Mano").size(27.0).strong().color(TEXTO),
                                );
                                ui.label(
                                    RichText::new("Segura").size(27.0).strong().color(ACENTO),
                                );
                                ui.label(
                                    RichText::new(t(idioma, "gestos_titulo_sufijo"))
                                        .size(20.0)
                                        .color(SUAVE),
                                );
                            });
                            ui.label(
                                RichText::new(t(idioma, "gestos_subtitulo"))
                                .size(13.5)
                                .color(SUAVE),
                            );
                        });
                    });
                    ui.add_space(20.0);

                    let gestos = [
                        (Gesto::Abierta, Vec2::new(0.45, 0.65)),
                        (Gesto::Senalar, Vec2::new(-0.15, 0.85)),
                        (Gesto::Pellizco, Vec2::new(-0.10, 0.90)),
                        (Gesto::Agarrar, Vec2::new(0.25, 0.80)),
                        (Gesto::Rueda, Vec2::new(0.75, 0.35)),
                        (Gesto::Teclado, Vec2::new(0.10, 0.90)),
                        (Gesto::Mirar, Vec2::new(0.65, 0.55)),
                        (Gesto::Espera, Vec2::ZERO),
                    ];
                    let hueco = 18.0;
                    let columnas = 4usize;
                    let ancho =
                        (ui.available_width() - hueco * (columnas as f32 - 1.0)) / columnas as f32;
                    let alto = ((ui.available_height() - hueco - 30.0) / 2.0).clamp(240.0, 360.0);
                    for fila in 0..2 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = hueco;
                            for columna in 0..columnas {
                                let (gesto, mirada) = gestos[fila * columnas + columna];
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ancho, alto),
                                    Sense::hover(),
                                );
                                let acento = if gesto == Gesto::Espera {
                                    Some(AMBAR)
                                } else {
                                    None
                                };
                                marco_tarjeta(ui.painter(), rect, acento);
                                // Resplandor tras la mano.
                                ui.painter().circle_filled(
                                    Pos2::new(rect.center().x, rect.top() + alto * 0.40),
                                    ancho * 0.30,
                                    alfa(ACENTO, 0.07),
                                );
                                dibujar_mano(
                                    ui.painter(),
                                    Pos2::new(rect.center().x, rect.top() + alto * 0.42),
                                    (alto * 0.62).min(ancho * 0.72),
                                    gesto,
                                    1.0,
                                    tiempo,
                                    mirada,
                                );
                                let mut texto = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(egui::Rect::from_min_max(
                                            Pos2::new(rect.left() + 18.0, rect.bottom() - 92.0),
                                            Pos2::new(rect.right() - 18.0, rect.bottom() - 14.0),
                                        ))
                                        .layout(Layout::top_down(Align::Center)),
                                );
                                texto.label(
                                    RichText::new(nombre_gesto(idioma, gesto))
                                        .size(19.0)
                                        .strong()
                                        .color(TEXTO),
                                );
                                texto.add_space(3.0);
                                texto.label(
                                    RichText::new(descripcion_gesto(idioma, gesto))
                                        .size(12.5)
                                        .color(SUAVE),
                                );
                            }
                        });
                        if fila == 0 {
                            ui.add_space(hueco);
                        }
                    }
                    ui.add_space(14.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(t(idioma, "gestos_pie"))
                            .size(13.0)
                            .color(TENUE),
                        );
                    });
                });
        });
    ctx.request_repaint_after(Duration::from_millis(300));
}

/// Portada profesional para el README: marca, lema en el idioma pedido
/// (con el lema en inglés o español como secundario), mano grande y
/// tres rasgos.
pub fn dibujar_portada(ctx: &egui::Context, idioma: Idioma) {
    aplicar_tema(ctx);
    instalar_fuente_cjk(ctx, idioma);
    // Lema secundario: inglés, salvo en inglés, que va el español.
    let lema_secundario = if idioma == Idioma::En {
        t(Idioma::Es, "lema")
    } else {
        t(Idioma::En, "lema")
    };
    let tiempo = ctx.input(|i| i.time);
    egui::CentralPanel::default()
        .frame(Frame::none().fill(FONDO))
        .show(ctx, |ui| {
            fondo_pantalla(ui.painter(), ui.max_rect());
            Frame::none()
                .inner_margin(Margin::symmetric(52.0, 44.0))
                .show(ui, |ui| {
                    let ancho_total = ui.available_width();
                    let alto_total = ui.available_height();
                    ui.horizontal(|ui| {
                        // Columna de texto.
                        ui.vertical(|ui| {
                            ui.set_width(ancho_total * 0.54);
                            ui.add_space(alto_total * 0.04);
                            chip(ui, t(idioma, "portada_chip"), ACENTO);
                            ui.add_space(22.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.label(
                                    RichText::new("Mano").size(76.0).strong().color(TEXTO),
                                );
                                ui.label(
                                    RichText::new("Segura").size(76.0).strong().color(ACENTO),
                                );
                            });
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(t(idioma, "lema"))
                                .size(25.0)
                                .strong()
                                .color(TEXTO),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lema_secundario)
                                .size(17.0)
                                .color(SUAVE),
                            );
                            ui.add_space(18.0);
                            ui.label(
                                RichText::new(t(idioma, "portada_descripcion"))
                                .size(15.5)
                                .color(SUAVE),
                            );
                            ui.add_space(30.0);

                            let rasgos: [(Icono, &str, &str, Color32); 3] = [
                                (
                                    Icono::Ventana,
                                    t(idioma, "rasgo_confinado_titulo"),
                                    t(idioma, "rasgo_confinado_desc"),
                                    ACENTO,
                                ),
                                (
                                    Icono::Escudo,
                                    t(idioma, "rasgo_permiso_titulo"),
                                    t(idioma, "rasgo_permiso_desc"),
                                    VIOLETA,
                                ),
                                (
                                    Icono::Ahorro,
                                    t(idioma, "rasgo_tokens_titulo"),
                                    t(idioma, "rasgo_tokens_desc"),
                                    AMBAR,
                                ),
                            ];
                            for (icono, titulo, descripcion, color) in rasgos {
                                ui.horizontal(|ui| {
                                    let (zona, _) = ui.allocate_exact_size(
                                        Vec2::new(54.0, 54.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        zona,
                                        Rounding::same(15.0),
                                        TARJETA,
                                    );
                                    ui.painter().rect_stroke(
                                        zona,
                                        Rounding::same(15.0),
                                        Stroke::new(1.0_f32, alfa(color, 0.5)),
                                    );
                                    dibujar_icono(ui.painter(), zona.center(), 28.0, icono, color);
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(titulo)
                                                .size(17.0)
                                                .strong()
                                                .color(TEXTO),
                                        );
                                        ui.label(
                                            RichText::new(descripcion)
                                                .size(13.5)
                                                .color(SUAVE),
                                        );
                                    });
                                });
                                ui.add_space(18.0);
                            }
                        });

                        ui.add_space(ancho_total * 0.03);

                        // Panel con la mano grande.
                        let ancho_panel = ancho_total * 0.40;
                        let alto_panel = (alto_total * 0.86).min(700.0);
                        let (panel, _) = ui.allocate_exact_size(
                            Vec2::new(ancho_panel, alto_panel),
                            Sense::hover(),
                        );
                        let painter = ui.painter().clone();
                        marco_tarjeta(&painter, panel, Some(ACENTO));
                        // Ventana esquemática dentro del panel.
                        let ventana = panel.shrink2(Vec2::new(30.0, 34.0));
                        painter.rect_filled(ventana, Rounding::same(14.0), FONDO_ALTO);
                        painter.rect_stroke(
                            ventana,
                            Rounding::same(14.0),
                            Stroke::new(1.0_f32, BORDE),
                        );
                        let barra = egui::Rect::from_min_max(
                            ventana.min,
                            Pos2::new(ventana.right(), ventana.top() + 34.0),
                        );
                        painter.rect_filled(
                            barra,
                            Rounding {
                                nw: 14.0,
                                ne: 14.0,
                                sw: 0.0,
                                se: 0.0,
                            },
                            TARJETA_ALTA,
                        );
                        painter.text(
                            Pos2::new(ventana.left() + 16.0, barra.center().y),
                            Align2::LEFT_CENTER,
                            t(idioma, "ventana_autorizada"),
                            FontId::proportional(13.0),
                            SUAVE,
                        );
                        painter.text(
                            Pos2::new(ventana.right() - 16.0, barra.center().y),
                            Align2::RIGHT_CENTER,
                            "—  ▢  ✕",
                            FontId::proportional(13.0),
                            TENUE,
                        );
                        for i in 0..6 {
                            let y = barra.bottom() + 34.0 + i as f32 * 34.0;
                            if y > ventana.bottom() - 90.0 {
                                break;
                            }
                            let ancho_linea = ventana.width()
                                * [0.78, 0.62, 0.72, 0.48, 0.66, 0.54][i];
                            painter.rect_filled(
                                egui::Rect::from_min_max(
                                    Pos2::new(ventana.left() + 26.0, y),
                                    Pos2::new(ventana.left() + 26.0 + ancho_linea, y + 11.0),
                                ),
                                Rounding::same(5.0),
                                alfa(TEXTO, 0.12),
                            );
                        }
                        // Elemento que la mano va a tocar.
                        let punto = Pos2::new(
                            ventana.left() + ventana.width() * 0.62,
                            ventana.bottom() - 92.0,
                        );
                        let elemento =
                            egui::Rect::from_center_size(punto, Vec2::new(170.0, 46.0));
                        painter.rect_filled(elemento, Rounding::same(11.0), alfa(ACENTO, 0.18));
                        painter.rect_stroke(
                            elemento,
                            Rounding::same(11.0),
                            Stroke::new(1.4_f32, ACENTO),
                        );
                        painter.text(
                            punto,
                            Align2::CENTER_CENTER,
                            t(idioma, "portada_aceptar"),
                            FontId::proportional(16.0),
                            TEXTO,
                        );
                        // Anillos y mano grande mirando al elemento.
                        let centro_mano = Pos2::new(
                            panel.center().x,
                            ventana.top() + ventana.height() * 0.40,
                        );
                        for (radio, alfa_anillo) in [(0.34_f32, 0.20_f32), (0.42, 0.10)] {
                            painter.circle_stroke(
                                centro_mano,
                                ancho_panel * radio,
                                Stroke::new(1.2_f32, alfa(ACENTO, alfa_anillo)),
                            );
                        }
                        painter.circle_filled(
                            centro_mano,
                            ancho_panel * 0.30,
                            alfa(ACENTO, 0.07),
                        );
                        dibujar_mano(
                            &painter,
                            centro_mano,
                            (ancho_panel * 0.66).min(360.0),
                            Gesto::Pellizco,
                            1.0,
                            tiempo,
                            (punto - centro_mano).normalized(),
                        );
                        // Pastilla de estado sobre el panel.
                        let texto_estado =
                            format!("● {}", t(idioma, "estado_activa"));
                        let ancho_pastilla = painter
                            .layout_no_wrap(
                                texto_estado.clone(),
                                FontId::proportional(13.5),
                                OSCURO,
                            )
                            .size()
                            .x
                            + 32.0;
                        let pastilla = egui::Rect::from_min_size(
                            Pos2::new(panel.left() + 24.0, panel.top() + 20.0),
                            Vec2::new(ancho_pastilla.max(118.0), 34.0),
                        );
                        painter.rect_filled(pastilla, Rounding::same(999.0), ACENTO);
                        painter.text(
                            pastilla.center(),
                            Align2::CENTER_CENTER,
                            texto_estado,
                            FontId::proportional(13.5),
                            OSCURO,
                        );
                    });
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(idioma, "portada_pie"))
                            .size(13.0)
                            .color(TENUE),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new("ManoSegura 3.0 · Rust + egui")
                                    .size(13.0)
                                    .color(TENUE),
                            );
                        });
                    });
                });
        });
    ctx.request_repaint_after(Duration::from_millis(300));
}
