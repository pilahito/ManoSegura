//! La mano guante con ojos de ManoSegura, dibujada solo con vectores de egui.
//!
//! Sin imágenes externas: palma, dedos, puño con banda de acento y dos ojos
//! que miran hacia el punto de acción. Se lee bien entre 64 y 96 px y escala
//! a tamaños de portada sin perder acabado (sombra suave, contorno, brillo y
//! costura del puño). El gesto `Oculta` no dibuja nada.

use eframe::egui::{self, epaint::EllipseShape, Color32, Pos2, Rounding, Shape, Stroke, Vec2};

use crate::logica::Gesto;

// Paleta del guante (coherente con el tema del panel).
const GUANTE: Color32 = Color32::from_rgb(0xF2, 0xF6, 0xFA);
const GUANTE_SOMBRA: Color32 = Color32::from_rgb(0xC9, 0xD6, 0xE4);
const GUANTE_LUZ: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const CONTORNO: Color32 = Color32::from_rgb(0x1D, 0x2B, 0x3A);
const ACENTO: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
const ACENTO_OSCURO: Color32 = Color32::from_rgb(0x1E, 0x9E, 0x6B);
const IRIS: Color32 = Color32::from_rgb(0x14, 0x3D, 0x2E);
const PUPILA: Color32 = Color32::from_rgb(0x0B, 0x14, 0x1D);

/// Aplica la opacidad global a un color (alfa no premultiplicado de egui).
fn con_opacidad(color: Color32, opacidad: f32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (a as f32 * opacidad.clamp(0.0, 1.0)) as u8)
}

/// Cápsula (segmento con extremos redondos) con contorno: primero el trazo
/// grueso de contorno y encima el relleno, para que el dedo se lea limpio.
fn capsula(painter: &egui::Painter, a: Pos2, b: Pos2, grosor: f32, relleno: Color32, opacidad: f32) {
    let contorno = con_opacidad(CONTORNO, opacidad);
    painter.line_segment([a, b], Stroke::new(grosor + grosor * 0.34, contorno));
    painter.circle_filled(a, (grosor + grosor * 0.34) / 2.0, contorno);
    painter.circle_filled(b, (grosor + grosor * 0.34) / 2.0, contorno);
    let color = con_opacidad(relleno, opacidad);
    painter.line_segment([a, b], Stroke::new(grosor, color));
    painter.circle_filled(a, grosor / 2.0, color);
    painter.circle_filled(b, grosor / 2.0, color);
    // Brillo fino en el lado superior izquierdo del dedo.
    let desplazamiento = Vec2::new(-grosor * 0.16, -grosor * 0.10);
    painter.line_segment(
        [a + desplazamiento, b + desplazamiento],
        Stroke::new((grosor * 0.20).max(1.0), con_opacidad(GUANTE_LUZ, opacidad * 0.55)),
    );
}

/// Dedo plegado: una protuberancia redondeada sobre la palma.
fn dedo_plegado(painter: &egui::Painter, centro: Pos2, radio: f32, opacidad: f32) {
    painter.circle_filled(centro, radio + radio * 0.16, con_opacidad(CONTORNO, opacidad));
    painter.circle_filled(centro, radio, con_opacidad(GUANTE, opacidad));
    painter.circle_filled(
        centro + Vec2::new(-radio * 0.28, -radio * 0.30),
        radio * 0.42,
        con_opacidad(GUANTE_LUZ, opacidad * 0.65),
    );
    // Pliegue del nudillo.
    painter.line_segment(
        [
            centro + Vec2::new(-radio * 0.55, radio * 0.28),
            centro + Vec2::new(radio * 0.55, radio * 0.28),
        ],
        Stroke::new((radio * 0.14).max(1.0), con_opacidad(GUANTE_SOMBRA, opacidad)),
    );
}

/// Arco de trazo (para la rueda y los halos) como polilínea suave.
fn arco(
    painter: &egui::Painter,
    centro: Pos2,
    radio: f32,
    desde: f32,
    hasta: f32,
    grosor: f32,
    color: Color32,
) {
    let pasos = 28;
    let puntos: Vec<Pos2> = (0..=pasos)
        .map(|i| {
            let angulo = desde + (hasta - desde) * (i as f32 / pasos as f32);
            centro + Vec2::new(angulo.cos(), angulo.sin()) * radio
        })
        .collect();
    painter.add(Shape::line(puntos, Stroke::new(grosor, color)));
}

/// Un ojo: blanco ovalado, iris de acento, pupila desplazada según la mirada,
/// brillo y parpadeo (la abertura vertical se cierra un instante).
#[allow(clippy::too_many_arguments)]
fn ojo(
    painter: &egui::Painter,
    centro: Pos2,
    radio: f32,
    mirada: Vec2,
    apertura: f32,
    opacidad: f32,
) {
    let radio_y = (radio * apertura).max(radio * 0.08);
    // Sombra suave tras el ojo para despegarlo del fondo.
    painter.add(Shape::Ellipse(EllipseShape {
        center: centro + Vec2::new(0.0, radio * 0.10),
        radius: Vec2::new(radio * 1.04, radio_y * 1.04),
        fill: con_opacidad(Color32::from_rgb(0x05, 0x0A, 0x10), opacidad * 0.28),
        stroke: Stroke::NONE.into(),
    }));
    painter.add(Shape::Ellipse(EllipseShape {
        center: centro,
        radius: Vec2::new(radio, radio_y),
        fill: con_opacidad(GUANTE_LUZ, opacidad),
        stroke: Stroke::new((radio * 0.14).max(1.2), con_opacidad(CONTORNO, opacidad)).into(),
    }));
    if apertura < 0.25 {
        // Ojo cerrado: solo la línea de las pestañas.
        painter.line_segment(
            [
                centro + Vec2::new(-radio * 0.72, 0.0),
                centro + Vec2::new(radio * 0.72, 0.0),
            ],
            Stroke::new((radio * 0.16).max(1.4), con_opacidad(CONTORNO, opacidad)),
        );
        return;
    }
    let desplazamiento = Vec2::new(
        mirada.x * radio * 0.34,
        mirada.y * radio_y * 0.34,
    );
    let iris = centro + desplazamiento;
    painter.circle_filled(iris, radio * 0.52 * apertura.sqrt(), con_opacidad(IRIS, opacidad));
    painter.circle_filled(
        iris,
        radio * 0.30 * apertura.sqrt(),
        con_opacidad(PUPILA, opacidad),
    );
    // Anillo de acento del iris y punto de luz.
    painter.circle_stroke(
        iris,
        radio * 0.52 * apertura.sqrt(),
        Stroke::new((radio * 0.10).max(1.0), con_opacidad(ACENTO, opacidad * 0.9)),
    );
    painter.circle_filled(
        iris + Vec2::new(-radio * 0.14, -radio * 0.16),
        (radio * 0.11).max(1.0),
        con_opacidad(GUANTE_LUZ, opacidad),
    );
}

/// Dibuja la mano guante con ojos centrada en `centro`.
///
/// - `tamano`: alto aproximado del conjunto (ojos + mano + puño) en puntos.
/// - `mirada`: vector (se normaliza y se limita) hacia el punto de acción;
///   las pupilas se desplazan en esa dirección. En `Espera` mira de frente.
/// - `tiempo`: segundos (de `ctx.input(|i| i.time)`), para parpadeo y el
///   leve balanceo; con tiempo fijo la imagen es estable.
/// - `opacidad`: 0.0–1.0.
pub fn dibujar_mano(
    painter: &egui::Painter,
    centro: Pos2,
    tamano: f32,
    gesto: Gesto,
    opacidad: f32,
    tiempo: f64,
    mirada: Vec2,
) {
    if matches!(gesto, Gesto::Oculta) || tamano <= 4.0 || opacidad <= 0.01 {
        return;
    }
    let t = tamano;
    let op = opacidad.clamp(0.0, 1.0);

    // Balanceo sutil de flotación (la mano «en alto» de Espera, casi quieta).
    let balanceo = if matches!(gesto, Gesto::Espera) {
        (tiempo * 1.1).sin() as f32 * t * 0.004
    } else {
        (tiempo * 1.9).sin() as f32 * t * 0.009
    };
    let c = centro + Vec2::new(0.0, balanceo);
    let p = |x: f32, y: f32| c + Vec2::new(x * t, y * t);

    // Sombra suave en el suelo, en tres capas para simular desenfoque.
    for (escala, alfa) in [(0.34_f32, 0.10_f32), (0.27, 0.14), (0.20, 0.18)] {
        painter.add(Shape::Ellipse(EllipseShape {
            center: p(0.02, 0.50),
            radius: Vec2::new(t * escala, t * escala * 0.26),
            fill: con_opacidad(Color32::from_rgb(0x03, 0x07, 0x0C), op * alfa),
            stroke: Stroke::NONE.into(),
        }));
    }

    // Halo de acento tras la mano en espera (pidiendo permiso, sin tapar).
    if matches!(gesto, Gesto::Espera) {
        let pulso = 0.5 + 0.5 * (tiempo * 2.2).sin() as f32;
        painter.circle_stroke(
            p(0.0, 0.02),
            t * (0.46 + pulso * 0.015),
            Stroke::new((t * 0.016).max(1.4), con_opacidad(ACENTO, op * (0.35 + pulso * 0.30))),
        );
        painter.circle_filled(p(0.0, 0.02), t * 0.46, con_opacidad(ACENTO, op * 0.06));
    }

    // ---- Dedos (detrás de la palma en su base) ----
    let grosor_dedo = t * 0.105;
    // Bases de los cuatro dedos sobre el borde superior de la palma.
    let bases = [-0.165_f32, -0.055, 0.055, 0.165];
    // El pulgar cruzado y los detalles sobre la palma se pintan después de
    // la palma, para que no queden tapados por ella.
    let mut pulgar_cruzado: Option<(Pos2, Pos2)> = None;
    let mut detalle_tras_palma = 0u8; // 1 = ondas del pellizco, 2 = líneas de agarre
    match gesto {
        Gesto::Abierta | Gesto::Mirar => {
            // Mano abierta y relajada; en Mirar, un poco más baja y abierta.
            let largos = [0.30_f32, 0.36, 0.34, 0.26];
            let apertura = if matches!(gesto, Gesto::Mirar) { 0.55 } else { 0.38 };
            for (i, base) in bases.iter().enumerate() {
                let inclinacion = (i as f32 - 1.5) * apertura * 0.10;
                capsula(
                    painter,
                    p(*base, -0.06),
                    p(base + inclinacion, -0.06 - largos[i]),
                    grosor_dedo,
                    GUANTE,
                    op,
                );
            }
            // Pulgar abierto a la izquierda.
            capsula(painter, p(-0.20, 0.16), p(-0.40, -0.04), grosor_dedo * 1.05, GUANTE, op);
        }
        Gesto::Senalar => {
            // Índice extendido hacia arriba; el resto, plegados.
            capsula(painter, p(-0.165, -0.06), p(-0.185, -0.46), grosor_dedo, GUANTE, op);
            for base in &bases[1..] {
                dedo_plegado(painter, p(*base, -0.075), t * 0.062, op);
            }
            pulgar_cruzado = Some((p(-0.22, 0.20), p(0.02, 0.02)));
            // Punto de acento en la yema que señala.
            painter.circle_filled(p(-0.185, -0.46), t * 0.028, con_opacidad(ACENTO, op));
        }
        Gesto::Pellizco => {
            // Índice y pulgar se tocan arriba (el clic); resto plegados.
            capsula(painter, p(-0.14, -0.05), p(-0.045, -0.34), grosor_dedo, GUANTE, op);
            capsula(painter, p(-0.23, 0.18), p(-0.045, -0.30), grosor_dedo * 1.05, GUANTE, op);
            for base in &bases[1..] {
                dedo_plegado(painter, p(*base + 0.02, -0.06), t * 0.062, op);
            }
            detalle_tras_palma = 1;
        }
        Gesto::Agarrar => {
            // Puño cerrado agarrando: nudillos en fila y pulgar cruzado.
            for base in &bases {
                dedo_plegado(painter, p(*base, -0.085), t * 0.066, op);
            }
            pulgar_cruzado = Some((p(-0.24, 0.22), p(0.10, 0.03)));
            detalle_tras_palma = 2;
        }
        Gesto::Rueda => {
            // Índice y corazón extendidos; anular y meñique plegados.
            capsula(painter, p(-0.165, -0.06), p(-0.20, -0.40), grosor_dedo, GUANTE, op);
            capsula(painter, p(-0.055, -0.06), p(-0.055, -0.43), grosor_dedo, GUANTE, op);
            for base in &bases[2..] {
                dedo_plegado(painter, p(*base, -0.075), t * 0.062, op);
            }
            pulgar_cruzado = Some((p(-0.22, 0.20), p(-0.02, 0.04)));
            // Arco con flecha: el giro de la rueda.
            let giro = (tiempo * 2.4) as f32;
            arco(
                painter,
                p(0.30, -0.28),
                t * 0.13,
                giro,
                giro + 4.2,
                (t * 0.022).max(1.6),
                con_opacidad(ACENTO, op * 0.95),
            );
            let punta = p(0.30, -0.28) + Vec2::new((giro + 4.2).cos(), (giro + 4.2).sin()) * t * 0.13;
            let tangente = Vec2::new(-(giro + 4.2).sin(), (giro + 4.2).cos());
            let normal = Vec2::new((giro + 4.2).cos(), (giro + 4.2).sin());
            painter.add(Shape::convex_polygon(
                vec![
                    punta + tangente * t * 0.055,
                    punta - tangente * t * 0.03 + normal * t * 0.045,
                    punta - tangente * t * 0.03 - normal * t * 0.045,
                ],
                con_opacidad(ACENTO, op),
                Stroke::NONE,
            ));
        }
        Gesto::Teclado => {
            // Dedos inclinados tecleando, con alturas alternas según el tiempo.
            for (i, base) in bases.iter().enumerate() {
                let golpe = ((tiempo * 7.0 + i as f64 * 1.7).sin() * 0.5 + 0.5) as f32;
                let punta_y = -0.24 - golpe * 0.07;
                capsula(
                    painter,
                    p(*base, -0.04),
                    p(base + 0.05, punta_y),
                    grosor_dedo,
                    GUANTE,
                    op,
                );
                // Tictac de la tecla pulsada.
                if golpe > 0.82 {
                    painter.circle_stroke(
                        p(base + 0.05, punta_y - 0.03),
                        t * 0.045,
                        Stroke::new((t * 0.012).max(1.0), con_opacidad(ACENTO, op * 0.8)),
                    );
                }
            }
            capsula(painter, p(-0.20, 0.18), p(-0.36, 0.02), grosor_dedo * 1.05, GUANTE, op);
        }
        Gesto::Espera => {
            // Mano en alto, dedos juntos: «espera, pido permiso».
            let largos = [0.32_f32, 0.37, 0.35, 0.28];
            for (i, base) in bases.iter().enumerate() {
                capsula(
                    painter,
                    p(*base, -0.06),
                    p(base * 1.04, -0.06 - largos[i]),
                    grosor_dedo,
                    GUANTE,
                    op,
                );
            }
            capsula(painter, p(-0.20, 0.16), p(-0.37, -0.02), grosor_dedo * 1.05, GUANTE, op);
        }
        Gesto::Oculta => unreachable!("Oculta ya ha salido antes de dibujar"),
    }

    // ---- Palma ----
    let palma = egui::Rect::from_center_size(p(0.0, 0.13), Vec2::new(t * 0.54, t * 0.50));
    painter.rect_filled(
        palma.expand(t * 0.018),
        Rounding::same(t * 0.20),
        con_opacidad(CONTORNO, op),
    );
    painter.rect_filled(palma, Rounding::same(t * 0.185), con_opacidad(GUANTE, op));
    // Volumen: luz arriba a la izquierda, sombra abajo a la derecha.
    painter.add(Shape::Ellipse(EllipseShape {
        center: p(-0.10, -0.01),
        radius: Vec2::new(t * 0.19, t * 0.13),
        fill: con_opacidad(GUANTE_LUZ, op * 0.55),
        stroke: Stroke::NONE.into(),
    }));
    painter.add(Shape::Ellipse(EllipseShape {
        center: p(0.13, 0.27),
        radius: Vec2::new(t * 0.17, t * 0.11),
        fill: con_opacidad(GUANTE_SOMBRA, op * 0.45),
        stroke: Stroke::NONE.into(),
    }));
    // Línea de la palma, muy suave.
    arco(
        painter,
        p(-0.02, 0.02),
        t * 0.17,
        0.35,
        2.45,
        (t * 0.012).max(1.0),
        con_opacidad(GUANTE_SOMBRA, op * 0.8),
    );
    if let Some((a, b)) = pulgar_cruzado {
        capsula(painter, a, b, grosor_dedo * 1.05, GUANTE, op);
    }
    if detalle_tras_palma == 1 {
        // Ondas del clic alrededor del pellizco.
        let fase = ((tiempo * 1.6) % 1.0) as f32;
        for i in 0..2 {
            let f = (fase + i as f32 * 0.5) % 1.0;
            painter.circle_stroke(
                p(-0.045, -0.34),
                t * (0.05 + f * 0.11),
                Stroke::new((t * 0.014).max(1.2), con_opacidad(ACENTO, op * (1.0 - f) * 0.85)),
            );
        }
        painter.circle_filled(p(-0.045, -0.34), t * 0.026, con_opacidad(ACENTO, op));
    } else if detalle_tras_palma == 2 {
        // Líneas de agarre sobre la palma.
        for i in 0..3 {
            let y = 0.16 + i as f32 * 0.07;
            painter.line_segment(
                [p(-0.13, y), p(0.13, y)],
                Stroke::new((t * 0.013).max(1.0), con_opacidad(GUANTE_SOMBRA, op * 0.9)),
            );
        }
    }
    if matches!(gesto, Gesto::Espera) {
        // Marca de pausa sobre la palma.
        for dx in [-0.055_f32, 0.055] {
            painter.rect_filled(
                egui::Rect::from_center_size(p(dx, 0.14), Vec2::new(t * 0.045, t * 0.16)),
                Rounding::same(t * 0.022),
                con_opacidad(ACENTO_OSCURO, op * 0.85),
            );
        }
    }

    // ---- Puño con banda de acento ----
    let puno = egui::Rect::from_center_size(p(0.0, 0.43), Vec2::new(t * 0.44, t * 0.17));
    painter.rect_filled(
        puno.expand(t * 0.016),
        Rounding::same(t * 0.075),
        con_opacidad(CONTORNO, op),
    );
    painter.rect_filled(puno, Rounding::same(t * 0.065), con_opacidad(GUANTE, op));
    let banda = egui::Rect::from_center_size(p(0.0, 0.465), Vec2::new(t * 0.44, t * 0.075));
    painter.rect_filled(banda, Rounding::same(t * 0.035), con_opacidad(ACENTO, op));
    painter.rect_filled(
        egui::Rect::from_center_size(p(0.0, 0.445), Vec2::new(t * 0.44, t * 0.022)),
        Rounding::same(t * 0.011),
        con_opacidad(GUANTE_LUZ, op * 0.35),
    );
    // Costura punteada del puño.
    let mut x = -0.18_f32;
    while x < 0.18 {
        painter.line_segment(
            [p(x, 0.398), p(x + 0.028, 0.398)],
            Stroke::new((t * 0.011).max(1.0), con_opacidad(GUANTE_SOMBRA, op)),
        );
        x += 0.055;
    }

    // ---- Ojos encima de la mano ----
    let mirada = if matches!(gesto, Gesto::Espera) {
        Vec2::ZERO
    } else if mirada.length() > 1.0 {
        mirada.normalized()
    } else {
        mirada
    };
    // Parpadeo cada ~4,2 s durante ~0,14 s.
    let fase = tiempo.rem_euclid(4.2);
    let apertura = if fase < 0.14 {
        let avance = (fase / 0.14) as f32;
        (1.0 - (avance * std::f32::consts::PI).sin()).clamp(0.06, 1.0)
    } else {
        1.0
    };
    let radio_ojo = if matches!(gesto, Gesto::Mirar) {
        t * 0.145
    } else {
        t * 0.122
    };
    let y_ojos = if matches!(gesto, Gesto::Mirar) { -0.40 } else { -0.385 };
    ojo(painter, p(-0.155, y_ojos), radio_ojo, mirada, apertura, op);
    ojo(painter, p(0.155, y_ojos), radio_ojo, mirada, apertura, op);
}

/// Nombre corto del gesto en español.
pub fn nombre_gesto(gesto: Gesto) -> &'static str {
    match gesto {
        Gesto::Abierta => "Mano abierta",
        Gesto::Senalar => "Señalar",
        Gesto::Pellizco => "Pellizco",
        Gesto::Agarrar => "Agarrar",
        Gesto::Rueda => "Rueda",
        Gesto::Teclado => "Teclado",
        Gesto::Mirar => "Mirar",
        Gesto::Espera => "En espera",
        Gesto::Oculta => "Oculta",
    }
}

/// Qué está haciendo la IA cuando se ve este gesto.
pub fn descripcion_gesto(gesto: Gesto) -> &'static str {
    match gesto {
        Gesto::Abierta => "Se desplaza por la ventana autorizada sin tocar nada.",
        Gesto::Senalar => "Apunta al elemento que va a usar, antes de actuar.",
        Gesto::Pellizco => "Hace clic en el punto que está mirando.",
        Gesto::Agarrar => "Arrastra un elemento de un punto a otro.",
        Gesto::Rueda => "Desplaza el contenido con la rueda del ratón.",
        Gesto::Teclado => "Escribe texto o pulsa una combinación de teclas.",
        Gesto::Mirar => "Lee la pantalla: captura, árbol de elementos o estado.",
        Gesto::Espera => "Mano en alto: espera tu permiso para continuar.",
        Gesto::Oculta => "La mano no se muestra en pantalla.",
    }
}
