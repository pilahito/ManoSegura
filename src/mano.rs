//! La mano guante con ojos de ManoSegura, dibujada solo con vectores de egui.
//!
//! Sin imágenes externas. La palma es una silueta orgánica (unión de elipses:
//! palma, nudillos, eminencia del pulgar y muñeca) con volumen por capas de
//! luz arriba a la izquierda y sombra abajo a la derecha. Los dedos son
//! cadenas articuladas de tres falanges que se estrechan, con nudillos,
//! pliegues, brillo lateral y yema; el pulgar tiene su propia articulación y
//! la eminencia tenar. El puño del guante lleva banda de acento, costuras
//! punteadas y un pequeño ojo bordado. Encima, dos ojos expresivos con iris
//! en capas (anillo oscuro, acento, luz), pupila que mira al punto de
//! acción, párpados, pestañas, cejas según el gesto y parpadeo natural.
//!
//! Se lee a tamaño pequeño (~46–84 px: se omiten los detalles finos) y a
//! tamaño de portada (costuras, estrías del iris, doble pliegue). Todo el
//! movimiento sale de `tiempo`: balanceo, micro-gestos de dedos, ondas de
//! clic y giro de rueda; el seguimiento suave lo hace quien llama. El gesto
//! `Oculta` no dibuja nada; la pausa es `Espera` (mano en alto).

use eframe::egui::{self, epaint::EllipseShape, Color32, Pos2, Rounding, Shape, Stroke, Vec2};

use crate::logica::Gesto;

// Paleta del guante (coherente con el tema del panel).
const GUANTE: Color32 = Color32::from_rgb(0xF2, 0xF6, 0xFA);
const GUANTE_MEDIO: Color32 = Color32::from_rgb(0xDF, 0xE9, 0xF2);
const GUANTE_SOMBRA: Color32 = Color32::from_rgb(0xB9, 0xCB, 0xDE);
const GUANTE_PROFUNDA: Color32 = Color32::from_rgb(0x93, 0xAB, 0xC4);
const GUANTE_LUZ: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const CONTORNO: Color32 = Color32::from_rgb(0x1D, 0x2B, 0x3A);
const ACENTO: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
const ACENTO_OSCURO: Color32 = Color32::from_rgb(0x1E, 0x9E, 0x6B);
const ACENTO_LUZ: Color32 = Color32::from_rgb(0x8A, 0xF5, 0xC6);
const IRIS: Color32 = Color32::from_rgb(0x10, 0x33, 0x26);
const PUPILA: Color32 = Color32::from_rgb(0x0B, 0x14, 0x1D);
const SOMBRA_SUELO: Color32 = Color32::from_rgb(0x03, 0x07, 0x0C);

/// Lienzo de la mano: coordenadas en unidades de `tamano` con el centro en
/// (0, 0); la mano ocupa aprox. x ∈ [-0.45, 0.45], y ∈ [-0.55, 0.55]
/// (ojos arriba, puño abajo). Aplica balanceo (rotación), escala de pulso y
/// opacidad global a todo lo que se dibuja.
struct Dibujo<'a> {
    painter: &'a egui::Painter,
    centro: Pos2,
    t: f32,
    op: f32,
    cos: f32,
    sin: f32,
    escala: f32,
    /// Grosor del contorno en puntos (limpio a cualquier tamaño).
    borde: f32,
    /// Nivel de detalle según tamaño: 0 mini, 1 medio, 2 grande.
    detalle: u8,
}

impl Dibujo<'_> {
    /// Punto en unidades de la mano → pantalla.
    fn p(&self, x: f32, y: f32) -> Pos2 {
        let (x, y) = (x * self.escala, y * self.escala);
        self.centro
            + Vec2::new(
                (x * self.cos - y * self.sin) * self.t,
                (x * self.sin + y * self.cos) * self.t,
            )
    }

    fn col(&self, color: Color32, alfa: f32) -> Color32 {
        let [r, g, b, a] = color.to_array();
        let alfa = (a as f32 / 255.0 * alfa * self.op).clamp(0.0, 1.0);
        Color32::from_rgba_unmultiplied(r, g, b, (alfa * 255.0) as u8)
    }

    /// Elipse (ejes en unidades de la mano; la rotación de balanceo es tan
    /// leve que los ejes se dejan alineados con la pantalla).
    fn elipse(&self, x: f32, y: f32, rx: f32, ry: f32, color: Color32, alfa: f32) {
        self.painter.add(Shape::Ellipse(EllipseShape {
            center: self.p(x, y),
            radius: Vec2::new(rx * self.t * self.escala, ry * self.t * self.escala),
            fill: self.col(color, alfa),
            stroke: Stroke::NONE.into(),
        }));
    }

    fn circulo(&self, x: f32, y: f32, radio: f32, color: Color32, alfa: f32) {
        self.painter
            .circle_filled(self.p(x, y), radio * self.t * self.escala, self.col(color, alfa));
    }

    fn anillo(&self, x: f32, y: f32, radio: f32, grosor: f32, color: Color32, alfa: f32) {
        self.painter.circle_stroke(
            self.p(x, y),
            radio * self.t * self.escala,
            Stroke::new(grosor, self.col(color, alfa)),
        );
    }

    /// Segmento con extremos redondos entre dos puntos de la mano.
    fn linea(&self, a: (f32, f32), b: (f32, f32), grosor: f32, color: Color32, alfa: f32) {
        let (pa, pb) = (self.p(a.0, a.1), self.p(b.0, b.1));
        self.painter
            .line_segment([pa, pb], Stroke::new(grosor, self.col(color, alfa)));
        self.painter.circle_filled(pa, grosor / 2.0, self.col(color, alfa));
        self.painter.circle_filled(pb, grosor / 2.0, self.col(color, alfa));
    }

    /// Polilínea suave por puntos de la mano (arcos, curvas, costuras).
    fn trazo(&self, puntos: &[(f32, f32)], grosor: f32, color: Color32, alfa: f32) {
        if puntos.len() < 2 {
            return;
        }
        let pts: Vec<Pos2> = puntos.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter
            .add(Shape::line(pts, Stroke::new(grosor, self.col(color, alfa))));
    }

    /// Arco de elipse: ángulos en radianes con el eje y hacia abajo
    /// (0 = derecha, π/2 = abajo, π = izquierda, 3π/2 = arriba).
    #[allow(clippy::too_many_arguments)]
    fn arco(
        &self,
        x: f32,
        y: f32,
        rx: f32,
        ry: f32,
        desde: f32,
        hasta: f32,
        grosor: f32,
        color: Color32,
        alfa: f32,
    ) {
        let pasos = 32;
        let puntos: Vec<(f32, f32)> = (0..=pasos)
            .map(|i| {
                let a = desde + (hasta - desde) * (i as f32 / pasos as f32);
                (x + a.cos() * rx, y + a.sin() * ry)
            })
            .collect();
        self.trazo(&puntos, grosor, color, alfa);
    }

    /// Curva cúbica de Bézier como trazo (líneas de la palma, cejas, pliegues).
    fn curva(
        &self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        p3: (f32, f32),
        grosor: f32,
        color: Color32,
        alfa: f32,
    ) {
        let pasos = 24;
        let puntos: Vec<(f32, f32)> = (0..=pasos)
            .map(|i| {
                let u = i as f32 / pasos as f32;
                let v = 1.0 - u;
                let (a, b, c, d) = (v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u);
                (
                    a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
                    a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
                )
            })
            .collect();
        self.trazo(&puntos, grosor, color, alfa);
    }

    /// Cápsula rellena sin contorno (una falange, un tramo del pulgar).
    fn capsula(&self, a: (f32, f32), b: (f32, f32), grosor: f32, color: Color32, alfa: f32) {
        self.linea(a, b, grosor * self.t * self.escala, color, alfa);
    }

    /// Cadena articulada (dedo o pulgar): primero el contorno de todos los
    /// tramos, luego el relleno con sombra lateral (abajo-derecha), brillo
    /// (arriba-izquierda), pliegues en las articulaciones y yema al final.
    /// `puntos` va de la base a la punta; `anchos` es el grosor por tramo.
    fn cadena(&self, puntos: &[(f32, f32)], anchos: &[f32], yema: bool) {
        let n = puntos.len() - 1;
        // Contorno: cápsulas ensanchadas; al ir todas antes que el relleno,
        // no quedan líneas internas en las articulaciones.
        for i in 0..n {
            let g = anchos[i] * self.t * self.escala + self.borde * 2.0;
            self.linea(puntos[i], puntos[i + 1], g, CONTORNO, 1.0);
        }
        for i in 0..n {
            let (a, b) = (puntos[i], puntos[i + 1]);
            let ancho = anchos[i];
            self.capsula(a, b, ancho, GUANTE, 1.0);
            // Normal hacia abajo-derecha (lado de sombra; luz arriba-izquierda).
            let dir = (b.0 - a.0, b.1 - a.1);
            let largo = (dir.0 * dir.0 + dir.1 * dir.1).sqrt().max(0.0001);
            let mut normal = (-dir.1 / largo, dir.0 / largo);
            if normal.0 + normal.1 < 0.0 {
                normal = (-normal.0, -normal.1);
            }
            let desplaza = |p: (f32, f32), d: f32| (p.0 + normal.0 * d, p.1 + normal.1 * d);
            let recorta = |u: f32| (a.0 + dir.0 * u, a.1 + dir.1 * u);
            // Sombra suave en el flanco inferior y brillo en el superior.
            self.capsula(
                desplaza(recorta(0.10), ancho * 0.21),
                desplaza(recorta(0.92), ancho * 0.21),
                ancho * 0.52,
                GUANTE_SOMBRA,
                0.42,
            );
            self.capsula(
                desplaza(recorta(0.14), -ancho * 0.23),
                desplaza(recorta(0.86), -ancho * 0.23),
                ancho * 0.32,
                GUANTE_LUZ,
                0.70,
            );
            // Nudillo: leve luz en la articulación inicial del tramo.
            if i > 0 {
                self.circulo(a.0, a.1, ancho * 0.30, GUANTE_LUZ, 0.35);
            }
        }
        // Pliegues de articulación: línea corta perpendicular al tramo.
        if self.detalle >= 1 {
            for i in 1..n {
                let (a, b) = (puntos[i], puntos[i + 1]);
                let dir = (b.0 - a.0, b.1 - a.1);
                let largo = (dir.0 * dir.0 + dir.1 * dir.1).sqrt().max(0.0001);
                let normal = (-dir.1 / largo, dir.0 / largo);
                let mitad = anchos[i] * 0.30;
                let grosor = (self.t * 0.009).max(1.0);
                self.linea(
                    (a.0 - normal.0 * mitad, a.1 - normal.1 * mitad),
                    (a.0 + normal.0 * mitad, a.1 + normal.1 * mitad),
                    grosor,
                    GUANTE_PROFUNDA,
                    0.55,
                );
                if self.detalle >= 2 {
                    // Segundo pliegue, más fino, un poco más allá.
                    let c = (a.0 + dir.0 / largo * 0.018, a.1 + dir.1 / largo * 0.018);
                    self.linea(
                        (c.0 - normal.0 * mitad * 0.8, c.1 - normal.1 * mitad * 0.8),
                        (c.0 + normal.0 * mitad * 0.8, c.1 + normal.1 * mitad * 0.8),
                        grosor * 0.8,
                        GUANTE_SOMBRA,
                        0.7,
                    );
                }
            }
        }
        if yema {
            // Yema del guante: óvalo claro cerca de la punta con su costura.
            let punta = puntos[n];
            let antes = puntos[n - 1];
            let dir = (punta.0 - antes.0, punta.1 - antes.1);
            let largo = (dir.0 * dir.0 + dir.1 * dir.1).sqrt().max(0.0001);
            let dir = (dir.0 / largo, dir.1 / largo);
            let ancho = anchos[n - 1];
            let centro = (
                punta.0 - dir.0 * ancho * 0.42,
                punta.1 - dir.1 * ancho * 0.42,
            );
            self.elipse(
                centro.0,
                centro.1,
                ancho * 0.30,
                ancho * 0.36,
                GUANTE_MEDIO,
                0.85,
            );
            self.elipse(
                centro.0 - ancho * 0.07,
                centro.1 - ancho * 0.09,
                ancho * 0.16,
                ancho * 0.20,
                GUANTE_LUZ,
                0.8,
            );
            if self.detalle >= 2 {
                // Costura punteada alrededor de la yema.
                let normal = (-dir.1, dir.0);
                for u in [-0.55_f32, -0.28, 0.0, 0.28, 0.55] {
                    let base = (
                        centro.0 + normal.0 * ancho * 0.36 * u - dir.0 * ancho * 0.30,
                        centro.1 + normal.1 * ancho * 0.36 * u - dir.1 * ancho * 0.30,
                    );
                    self.circulo(base.0, base.1, 0.006, GUANTE_PROFUNDA, 0.8);
                }
            }
        }
    }

    /// Dedo extendido: tres falanges desde `base`, con `angulo` inicial
    /// (radianes desde la vertical, positivo hacia la derecha) y flexión
    /// acumulada en cada articulación.
    fn dedo(
        &self,
        base: (f32, f32),
        angulo: f32,
        largos: [f32; 3],
        flexiones: [f32; 2],
        ancho: f32,
    ) {
        let mut puntos = vec![base];
        let mut pos = base;
        let mut ang = angulo;
        for (i, largo) in largos.iter().enumerate() {
            pos = (pos.0 + ang.sin() * largo, pos.1 - ang.cos() * largo);
            puntos.push(pos);
            if i < 2 {
                ang += flexiones[i];
            }
        }
        self.cadena(
            &puntos,
            &[ancho, ancho * 0.93, ancho * 0.84],
            self.detalle >= 1,
        );
    }

    /// Dedo plegado sobre el frente de la palma: nudillo arriba, dos tramos
    /// bajando con leve curva hacia `deriva` y yema al final.
    fn dedo_plegado(&self, x: f32, y: f32, ancho: f32, largo: f32, deriva: f32) {
        let puntos = [
            (x, y - 0.015),
            (x + deriva * 0.35, y + largo * 0.52),
            (x + deriva, y + largo),
        ];
        self.cadena(&puntos, &[ancho, ancho * 0.94], false);
        // Luz del nudillo y pliegue donde el dedo se dobla.
        self.elipse(x - ancho * 0.14, y + 0.008, ancho * 0.30, ancho * 0.22, GUANTE_LUZ, 0.75);
        if self.detalle >= 1 {
            let grosor = (self.t * 0.009).max(1.0);
            self.curva(
                (x - ancho * 0.34, y + largo * 0.40),
                (x - ancho * 0.10, y + largo * 0.50),
                (x + ancho * 0.16, y + largo * 0.50),
                (x + ancho * 0.36, y + largo * 0.40),
                grosor,
                GUANTE_PROFUNDA,
                0.5,
            );
            // Yema visible al final del pliegue.
            self.elipse(
                x + deriva,
                y + largo - ancho * 0.10,
                ancho * 0.30,
                ancho * 0.24,
                GUANTE_MEDIO,
                0.9,
            );
        }
    }

    /// Destello de cuatro puntas (clic, mirada).
    fn destello(&self, x: f32, y: f32, radio: f32, alfa: f32) {
        let fino = radio * 0.30;
        let puntos = vec![
            self.p(x, y - radio),
            self.p(x + fino, y - fino),
            self.p(x + radio, y),
            self.p(x + fino, y + fino),
            self.p(x, y + radio),
            self.p(x - fino, y + fino),
            self.p(x - radio, y),
            self.p(x - fino, y - fino),
        ];
        self.painter.add(Shape::convex_polygon(
            puntos,
            self.col(ACENTO, alfa),
            Stroke::NONE,
        ));
    }
}

// Bases de los cuatro dedos (índice, corazón, anular, meñique) sobre el
// borde superior de la palma, con su arco de nudillos.
const BASES: [(f32, f32); 4] = [
    (-0.185, 0.035),
    (-0.062, 0.018),
    (0.062, 0.022),
    (0.180, 0.048),
];
const ANCHOS: [f32; 4] = [0.098, 0.102, 0.098, 0.084];
const LARGOS: [[f32; 3]; 4] = [
    [0.132, 0.102, 0.082], // índice
    [0.148, 0.114, 0.092], // corazón
    [0.140, 0.108, 0.086], // anular
    [0.108, 0.082, 0.066], // meñique
];

/// Palma orgánica con volumen: silueta por unión de elipses (contorno
/// primero, relleno después) y capas de luz/sombra dentro.
fn palma(d: &Dibujo) {
    // (x, y, rx, ry): palma, nudillos, eminencia del pulgar, borde externo
    // y muñeca que entra en el puño.
    const PIEZAS: [(f32, f32, f32, f32); 5] = [
        (0.0, 0.150, 0.255, 0.215),
        (0.0, 0.020, 0.235, 0.078),
        (-0.155, 0.205, 0.125, 0.160),
        (0.165, 0.195, 0.110, 0.148),
        (0.0, 0.330, 0.190, 0.100),
    ];
    let extra = d.borde / d.t;
    for &(x, y, rx, ry) in &PIEZAS {
        d.elipse(x, y, rx + extra, ry + extra, CONTORNO, 1.0);
    }
    for &(x, y, rx, ry) in &PIEZAS {
        d.elipse(x, y, rx, ry, GUANTE, 1.0);
    }
    // Volumen: sombra abajo-derecha en dos capas, luz arriba-izquierda.
    d.elipse(0.070, 0.220, 0.150, 0.148, GUANTE_SOMBRA, 0.38);
    d.elipse(0.120, 0.285, 0.095, 0.082, GUANTE_PROFUNDA, 0.26);
    d.elipse(-0.080, 0.065, 0.120, 0.100, GUANTE_LUZ, 0.55);
    d.elipse(-0.145, 0.190, 0.085, 0.118, GUANTE_LUZ, 0.34); // eminencia tenar
    d.elipse(0.0, -0.012, 0.195, 0.048, GUANTE_LUZ, 0.32); // luz de nudillos
    d.elipse(0.155, 0.120, 0.062, 0.110, GUANTE_MEDIO, 0.45); // borde externo
    // Luz de borde en el lado superior izquierdo de la silueta.
    d.arco(
        0.0,
        0.150,
        0.238,
        0.198,
        std::f32::consts::PI * 1.02,
        std::f32::consts::PI * 1.52,
        (d.t * 0.011).max(1.0),
        GUANTE_LUZ,
        0.65,
    );
    if d.detalle >= 1 {
        // Líneas de la palma, muy suaves: corazón, cabeza y vida.
        let grosor = (d.t * 0.0085).max(1.0);
        d.curva(
            (0.205, 0.075),
            (0.090, 0.035),
            (-0.020, 0.030),
            (-0.105, 0.055),
            grosor,
            GUANTE_PROFUNDA,
            0.38,
        );
        d.curva(
            (-0.175, 0.105),
            (-0.060, 0.125),
            (0.060, 0.140),
            (0.155, 0.130),
            grosor,
            GUANTE_PROFUNDA,
            0.32,
        );
        d.curva(
            (-0.165, 0.045),
            (-0.205, 0.160),
            (-0.150, 0.275),
            (-0.045, 0.320),
            grosor,
            GUANTE_PROFUNDA,
            0.40,
        );
    }
}

/// Puño del guante: trapecio redondeado que abraza la muñeca, con banda de
/// acento, ojo bordado, costuras punteadas y sombra lateral.
fn puno(d: &Dibujo, mirada: Vec2) {
    // Trapecio con esquinas redondeadas muestreado como polígono convexo.
    let trapecio = |y0: f32, y1: f32, mitad0: f32, mitad1: f32, radio: f32| -> Vec<Pos2> {
        let mut pts = Vec::new();
        let esquinas = [
            (-mitad0 + radio, y0 + radio, std::f32::consts::PI, 1.5 * std::f32::consts::PI),
            (mitad0 - radio, y0 + radio, 1.5 * std::f32::consts::PI, 2.0 * std::f32::consts::PI),
            (mitad1 - radio, y1 - radio, 0.0, 0.5 * std::f32::consts::PI),
            (-mitad1 + radio, y1 - radio, 0.5 * std::f32::consts::PI, std::f32::consts::PI),
        ];
        for (cx, cy, desde, hasta) in esquinas {
            for i in 0..=6 {
                let a = desde + (hasta - desde) * (i as f32 / 6.0);
                pts.push(d.p(cx + a.cos() * radio, cy + a.sin() * radio));
            }
        }
        pts
    };
    // Cuerpo del puño con contorno (trazo centrado en el borde).
    d.painter.add(Shape::convex_polygon(
        trapecio(0.332, 0.498, 0.208, 0.242, 0.048),
        d.col(GUANTE, 1.0),
        Stroke::new(d.borde * 2.0, d.col(CONTORNO, 1.0)),
    ));
    // Degradado por bandas y sombra del lado derecho.
    d.elipse(0.0, 0.375, 0.185, 0.040, GUANTE_LUZ, 0.45);
    d.elipse(0.105, 0.420, 0.105, 0.075, GUANTE_SOMBRA, 0.35);
    // Sombra que la palma proyecta sobre el puño.
    d.arco(
        0.0,
        0.300,
        0.195,
        0.055,
        std::f32::consts::PI * 0.12,
        std::f32::consts::PI * 0.88,
        (d.t * 0.014).max(1.2),
        GUANTE_PROFUNDA,
        0.45,
    );
    // Banda de acento inferior con luz arriba y borde oscuro abajo.
    d.painter.add(Shape::convex_polygon(
        trapecio(0.438, 0.498, 0.233, 0.242, 0.036),
        d.col(ACENTO, 1.0),
        Stroke::NONE,
    ));
    d.linea(
        (-0.205, 0.444),
        (0.205, 0.444),
        (d.t * 0.012).max(1.0),
        ACENTO_LUZ,
        0.85,
    );
    d.arco(
        0.0,
        0.452,
        0.228,
        0.046,
        std::f32::consts::PI * 0.08,
        std::f32::consts::PI * 0.92,
        (d.t * 0.011).max(1.0),
        ACENTO_OSCURO,
        0.8,
    );
    // Sombra lateral sobre la banda (volumen cilíndrico del puño).
    d.elipse(0.150, 0.468, 0.075, 0.028, ACENTO_OSCURO, 0.35);
    d.elipse(-0.130, 0.462, 0.080, 0.024, ACENTO_LUZ, 0.45);
    if d.detalle >= 1 {
        // Costuras punteadas: sobre la banda y en el borde superior del puño.
        let grosor = (d.t * 0.010).max(1.0);
        let mut x = -0.185_f32;
        while x < 0.185 {
            if x.abs() > 0.045 {
                // Deja sitio al ojo bordado central.
                d.linea((x, 0.470), (x + 0.026, 0.470), grosor, GUANTE_LUZ, 0.75);
            }
            d.linea((x, 0.362), (x + 0.026, 0.362), grosor, GUANTE_PROFUNDA, 0.65);
            x += 0.052;
        }
    }
    // Ojo bordado en la banda: mira en la misma dirección que los ojos.
    d.circulo(0.0, 0.470, 0.027, GUANTE_LUZ, 0.95);
    d.circulo(
        mirada.x * 0.009,
        0.470 + mirada.y * 0.007,
        0.0125,
        IRIS,
        1.0,
    );
    d.circulo(-0.008, 0.462, 0.005, GUANTE_LUZ, 0.9);
}

/// Un ojo expresivo: blanco ovalado con sombra inferior, iris en capas con
/// anillo oscuro y estrías, pupila desplazada según la mirada, brillos,
/// párpado superior con pestañas, párpado inferior y ceja.
/// `lado`: -1 ojo izquierdo, +1 derecho. `ceja`: (subida, enojo) en
/// unidades de la mano; enojo baja el extremo interior de la ceja.
#[allow(clippy::too_many_arguments)]
fn ojo(
    d: &Dibujo,
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    mirada: Vec2,
    apertura: f32,
    lado: f32,
    ceja: (f32, f32),
) {
    let ry_abierto = ry * apertura.clamp(0.05, 1.0);
    // Sombra suave que despega el ojo de los dedos/fondo.
    d.elipse(x + 0.006, y + ry * 0.16, rx * 1.02, ry_abierto * 1.02, SOMBRA_SUELO, 0.22);
    // Blanco con contorno y sombra azulada en la parte baja.
    d.elipse(x, y, rx + d.borde / d.t, ry_abierto + d.borde / d.t, CONTORNO, 1.0);
    d.elipse(x, y, rx, ry_abierto, GUANTE_LUZ, 1.0);
    if apertura < 0.22 {
        // Ojo cerrado: curva de pestañas hacia abajo y tres pestañitas.
        let grosor = (d.t * 0.018).max(1.6);
        d.curva(
            (x - rx * 0.78, y - ry * 0.10),
            (x - rx * 0.30, y + ry * 0.28),
            (x + rx * 0.30, y + ry * 0.28),
            (x + rx * 0.78, y - ry * 0.10),
            grosor,
            CONTORNO,
            1.0,
        );
        if d.t >= 70.0 {
            for u in [-0.45_f32, 0.0, 0.45] {
                d.linea(
                    (x + rx * u, y + ry * 0.20),
                    (x + rx * u * 1.15, y + ry * 0.42),
                    grosor * 0.7,
                    CONTORNO,
                    1.0,
                );
            }
        }
    } else {
        d.elipse(x, y + ry_abierto * 0.55, rx * 0.82, ry_abierto * 0.42, GUANTE_SOMBRA, 0.35);
        // Iris en capas: base oscura, acento, luz arriba-izquierda y anillo.
        let iris_x = x + mirada.x * rx * 0.34;
        let iris_y = y + mirada.y * ry * 0.30;
        let r_iris = rx * 0.50;
        let ry_iris = r_iris * (0.35 + 0.65 * apertura);
        d.elipse(iris_x, iris_y, r_iris, ry_iris, ACENTO_OSCURO, 1.0);
        d.elipse(
            iris_x - r_iris * 0.16,
            iris_y - ry_iris * 0.18,
            r_iris * 0.84,
            ry_iris * 0.84,
            ACENTO,
            0.95,
        );
        d.elipse(
            iris_x - r_iris * 0.34,
            iris_y - ry_iris * 0.38,
            r_iris * 0.48,
            ry_iris * 0.48,
            ACENTO_LUZ,
            0.85,
        );
        if d.detalle >= 2 {
            // Estrías radiales del iris.
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                d.linea(
                    (
                        iris_x + a.cos() * r_iris * 0.55,
                        iris_y + a.sin() * ry_iris * 0.55,
                    ),
                    (
                        iris_x + a.cos() * r_iris * 0.92,
                        iris_y + a.sin() * ry_iris * 0.92,
                    ),
                    (d.t * 0.006).max(0.8),
                    IRIS,
                    0.35,
                );
            }
        }
        d.arco(
            iris_x,
            iris_y,
            r_iris,
            ry_iris,
            0.0,
            std::f32::consts::TAU,
            (d.t * 0.012).max(1.0),
            IRIS,
            0.9,
        );
        // Pupila y brillos.
        d.elipse(iris_x, iris_y, r_iris * 0.52, ry_iris * 0.52, PUPILA, 1.0);
        d.circulo(
            iris_x - r_iris * 0.30,
            iris_y - ry_iris * 0.34,
            r_iris * 0.20,
            GUANTE_LUZ,
            1.0,
        );
        d.circulo(
            iris_x + r_iris * 0.34,
            iris_y + ry_iris * 0.38,
            r_iris * 0.10,
            GUANTE_LUZ,
            0.85,
        );
        // Párpado superior: sombra del pliegue y línea de pestañas.
        d.arco(
            x,
            y - ry_abierto * 0.10,
            rx * 0.94,
            ry_abierto * 0.92,
            std::f32::consts::PI * 1.08,
            std::f32::consts::PI * 1.92,
            (d.t * 0.020).max(1.4),
            GUANTE_SOMBRA,
            0.45,
        );
        d.arco(
            x,
            y,
            rx * 0.99,
            ry_abierto * 0.99,
            std::f32::consts::PI * 1.04,
            std::f32::consts::PI * 1.96,
            (d.t * 0.017).max(1.4),
            CONTORNO,
            1.0,
        );
        // Pestañas en la esquina externa superior.
        if d.t >= 70.0 && apertura > 0.55 {
            let grosor = (d.t * 0.013).max(1.1);
            for (a, largo) in [(0.55_f32, 0.030_f32), (0.88, 0.036), (1.20, 0.030)] {
                let base = (x + lado * a.sin() * rx * 0.99, y - a.cos() * ry_abierto * 0.99);
                let punta = (
                    base.0 + lado * largo * (0.55 + a * 0.35),
                    base.1 - largo * (1.05 - a * 0.45),
                );
                d.linea(base, punta, grosor, CONTORNO, 1.0);
            }
        }
        // Párpado inferior, fino y suave.
        d.arco(
            x,
            y,
            rx * 0.88,
            ry_abierto * 0.90,
            std::f32::consts::PI * 0.18,
            std::f32::consts::PI * 0.82,
            (d.t * 0.009).max(0.9),
            GUANTE_PROFUNDA,
            0.55,
        );
    }
    // Ceja según el gesto (solo si hay tamaño para leerla).
    if d.t >= 72.0 {
        let (subida, enojo) = ceja;
        let y_base = y - ry * 0.98 - subida * 0.7;
        let interior = (x - lado * rx * 0.52, y_base + enojo);
        let exterior = (x + lado * rx * 0.70, y_base - enojo * 0.45);
        let grosor = (d.t * 0.021).max(1.7);
        d.curva(
            interior,
            (x - lado * rx * 0.10, y_base - ry * 0.20 + enojo * 0.4),
            (x + lado * rx * 0.38, y_base - ry * 0.20 - enojo * 0.2),
            exterior,
            grosor,
            CONTORNO,
            0.92,
        );
    }
}

/// Apertura de los ojos con parpadeo natural: cada ~4,7 s un parpadeo de
/// 0,16 s y, en ciclos alternos, un segundo parpadeo corto tras él.
fn apertura_parpadeo(tiempo: f64) -> f32 {
    let total = tiempo + 2.3; // a tiempo 0 los ojos están abiertos
    let ciclo = (total / 4.7).floor();
    let fase = total.rem_euclid(4.7);
    let parpadeo = |inicio: f64, duracion: f64| -> f32 {
        if fase >= inicio && fase < inicio + duracion {
            let u = ((fase - inicio) / duracion) as f32;
            (1.0 - (u * std::f32::consts::PI).sin()).clamp(0.05, 1.0)
        } else {
            1.0
        }
    };
    let mut apertura = parpadeo(0.0, 0.16);
    if (ciclo as i64) % 2 == 0 {
        apertura = apertura.min(parpadeo(0.30, 0.13));
    }
    apertura
}

/// Dibuja la mano guante con ojos centrada en `centro`.
///
/// - `tamano`: alto aproximado del conjunto (ojos + mano + puño) en puntos.
/// - `mirada`: vector (se normaliza y se limita) hacia el punto de acción;
///   las pupilas se desplazan en esa dirección. En `Espera` mira de frente.
/// - `tiempo`: segundos (de `ctx.input(|i| i.time)`), para parpadeo,
///   balanceo y micro-gestos; con tiempo fijo la imagen es estable.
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
    let tiempo_f = tiempo as f32;

    // Movimiento con vida, distinto por gesto y siempre sutil: flotación,
    // balanceo y un leve pulso de escala en el pellizco.
    let (balanceo_y, rotacion, escala) = match gesto {
        Gesto::Espera => (
            (tiempo * 1.15).sin() as f32 * 0.004,
            (tiempo * 1.15).sin() as f32 * 0.008,
            1.0,
        ),
        Gesto::Pellizco => (
            (tiempo * 2.0).sin() as f32 * 0.006,
            (tiempo * 2.0).sin() as f32 * 0.010,
            1.0 + (tiempo * 3.1).sin() as f32 * 0.006,
        ),
        Gesto::Teclado => (
            ((tiempo * 7.0).sin().abs()) as f32 * 0.005,
            (tiempo * 3.5).sin() as f32 * 0.008,
            1.0,
        ),
        Gesto::Agarrar => (
            (tiempo * 2.2).sin() as f32 * 0.005,
            (tiempo * 2.2).sin() as f32 * 0.012,
            1.0 + (tiempo * 2.2).sin() as f32 * 0.004,
        ),
        Gesto::Mirar => (
            (tiempo * 1.6).sin() as f32 * 0.007,
            (tiempo * 0.85).sin() as f32 * 0.014,
            1.0,
        ),
        Gesto::Senalar => (
            (tiempo * 1.9).sin() as f32 * 0.006,
            -0.018 + (tiempo * 1.9).sin() as f32 * 0.006,
            1.0,
        ),
        _ => (
            (tiempo * 1.9).sin() as f32 * 0.009,
            (tiempo * 1.55).sin() as f32 * 0.018,
            1.0,
        ),
    };
    let d = Dibujo {
        painter,
        centro: centro + Vec2::new(0.0, balanceo_y * t),
        t,
        op,
        cos: rotacion.cos(),
        sin: rotacion.sin(),
        escala,
        borde: (t * 0.0145).clamp(1.15, 4.6),
        detalle: if t < 85.0 {
            0
        } else if t < 150.0 {
            1
        } else {
            2
        },
    };

    // Sombra suave en el suelo (luz arriba-izquierda → sombra abajo-derecha),
    // en capas para simular desenfoque; respira con la flotación.
    let sombra_escala = 1.0 - balanceo_y * 2.2;
    for (rx, alfa) in [(0.315_f32, 0.09_f32), (0.260, 0.12), (0.200, 0.15), (0.140, 0.16)] {
        d.elipse(
            0.030,
            0.532,
            rx * sombra_escala,
            rx * 0.155 * sombra_escala,
            SOMBRA_SUELO,
            alfa,
        );
    }

    // Halo de acento tras la mano en espera (pidiendo permiso, sin tapar).
    if matches!(gesto, Gesto::Espera) {
        let pulso = 0.5 + 0.5 * (tiempo * 2.2).sin() as f32;
        d.circulo(0.0, 0.0, 0.465, ACENTO, 0.055 + pulso * 0.03);
        d.anillo(
            0.0,
            0.0,
            0.465 + pulso * 0.012,
            (t * 0.016).max(1.4),
            ACENTO,
            0.32 + pulso * 0.30,
        );
    }

    // ---- Detrás de la palma: dedos extendidos y pulgar abierto ----
    // (la palma tapa sus bases y da la separación de nudillos).
    match gesto {
        Gesto::Abierta | Gesto::Mirar => {
            let mirar = matches!(gesto, Gesto::Mirar);
            // Abanico natural; en Mirar, más abierta, relajada y baja.
            let angulos = if mirar {
                [-0.30_f32, -0.10, 0.11, 0.34]
            } else {
                [-0.21, -0.07, 0.08, 0.25]
            };
            let curva = if mirar { 0.16 } else { 0.09 };
            for i in 0..4 {
                // Micro-oleaje: cada dedo respira con su fase.
                let oleaje = (tiempo_f * 2.0 + i as f32 * 0.9).sin() * 0.016;
                let signo = if i < 2 { 1.0 } else { -1.0 };
                let largos = if mirar {
                    [
                        LARGOS[i][0] * 0.94,
                        LARGOS[i][1] * 0.94,
                        LARGOS[i][2] * 0.94,
                    ]
                } else {
                    LARGOS[i]
                };
                d.dedo(
                    BASES[i],
                    angulos[i] + oleaje,
                    largos,
                    [curva * signo, curva * 1.35 * signo],
                    ANCHOS[i],
                );
            }
            // Pulgar abierto a la izquierda, con su articulación.
            let punta = if mirar { (-0.405, 0.045) } else { (-0.398, -0.018) };
            d.cadena(
                &[(-0.155, 0.265), (-0.295, 0.135), punta],
                &[0.118, 0.106],
                d.detalle >= 1,
            );
        }
        Gesto::Senalar => {
            // Índice extendido hacia arriba-izquierda, junto a los ojos.
            let pulso = (tiempo_f * 2.6).sin() * 0.012;
            d.dedo(
                BASES[0],
                -0.245 + pulso,
                [0.150, 0.116, 0.096],
                [0.035, 0.050],
                ANCHOS[0],
            );
        }
        Gesto::Pellizco => {
            // Índice curvándose hacia abajo y pulgar subiendo: se tocan.
            let apriete = 0.5 + 0.5 * (tiempo_f * 3.1).sin();
            let toque = (-0.072, -0.212 + apriete * 0.006);
            d.cadena(
                &[BASES[0], (-0.202, -0.088), (-0.158, -0.172), toque],
                &[0.098, 0.092, 0.085],
                false,
            );
            d.cadena(
                &[(-0.150, 0.245), (-0.205, 0.055), (-0.190, -0.098), toque],
                &[0.120, 0.110, 0.100],
                false,
            );
        }
        Gesto::Rueda => {
            // Índice y corazón extendidos, flexionándose por turnos como
            // al girar la rueda del ratón.
            for (i, fase) in [(0_usize, 0.0_f32), (1, std::f32::consts::PI)] {
                let giro = 0.5 + 0.5 * (tiempo_f * 3.4 + fase).sin();
                d.dedo(
                    BASES[i],
                    [-0.11, 0.01][i],
                    LARGOS[i],
                    [0.07 + giro * 0.30, 0.09 + giro * 0.40],
                    ANCHOS[i],
                );
            }
        }
        Gesto::Espera => {
            // Mano en alto de frente: dedos juntos y rectos, pulgar abierto.
            let angulos = [-0.075_f32, -0.025, 0.030, 0.095];
            for i in 0..4 {
                let oleaje = (tiempo_f * 1.6 + i as f32 * 0.7).sin() * 0.007;
                d.dedo(BASES[i], angulos[i] + oleaje, LARGOS[i], [0.025, 0.035], ANCHOS[i]);
            }
            d.cadena(
                &[(-0.155, 0.265), (-0.290, 0.140), (-0.388, 0.002)],
                &[0.118, 0.106],
                d.detalle >= 1,
            );
        }
        // Agarrar y Teclado se dibujan sobre el frente de la palma.
        Gesto::Agarrar | Gesto::Teclado | Gesto::Oculta => {}
    }

    // ---- Palma ----
    palma(&d);

    // ---- Sobre el frente de la palma: dedos plegados, pulgar que sujeta,
    // teclas, marcas y efectos de cada gesto ----
    match gesto {
        Gesto::Senalar => {
            // Corazón, anular y meñique plegados; el pulgar los sujeta.
            for (i, deriva) in [(1_usize, -0.012_f32), (2, 0.0), (3, 0.010)] {
                d.dedo_plegado(BASES[i].0, 0.005, ANCHOS[i] + 0.006, 0.128, deriva);
            }
            d.cadena(
                &[(-0.225, 0.225), (-0.115, 0.145), (0.035, 0.165)],
                &[0.112, 0.102],
                d.detalle >= 1,
            );
            // Punto de acento con pulso en la yema que señala.
            let pulso = 0.5 + 0.5 * (tiempo_f * 2.6).sin();
            d.anillo(-0.262, -0.318, 0.030 + pulso * 0.014, (t * 0.013).max(1.2), ACENTO, 0.85 - pulso * 0.4);
            d.circulo(-0.262, -0.318, 0.016, ACENTO, 1.0);
        }
        Gesto::Pellizco => {
            for (i, deriva) in [(1_usize, -0.016_f32), (2, -0.004), (3, 0.008)] {
                d.dedo_plegado(BASES[i].0 + 0.012, 0.012, ANCHOS[i] + 0.006, 0.122, deriva);
            }
            // Ondas del clic y destello en el punto de contacto.
            let toque = (-0.072, -0.209);
            for i in 0..2 {
                let f = ((tiempo * 1.5) as f32 + i as f32 * 0.5).rem_euclid(1.0);
                d.anillo(
                    toque.0,
                    toque.1,
                    0.045 + f * 0.115,
                    (t * 0.014).max(1.2),
                    ACENTO,
                    (1.0 - f) * 0.8,
                );
            }
            let pulso = 0.5 + 0.5 * (tiempo_f * 3.1).sin();
            d.destello(toque.0, toque.1, 0.034 + pulso * 0.012, 0.95);
            d.circulo(toque.0, toque.1, 0.013, ACENTO_LUZ, 1.0);
        }
        Gesto::Agarrar => {
            // Puño cerrado: cuatro dedos plegados en fila sobre la palma y
            // el pulgar envolviendo por debajo, como al arrastrar.
            let largos = [0.140_f32, 0.152, 0.146, 0.126];
            for i in 0..4 {
                let deriva = [-0.010_f32, -0.003, 0.004, 0.010][i];
                d.dedo_plegado(BASES[i].0, -0.002, ANCHOS[i] + 0.008, largos[i], deriva);
            }
            d.cadena(
                &[(-0.235, 0.250), (-0.105, 0.195), (0.075, 0.180), (0.150, 0.205)],
                &[0.114, 0.106, 0.098],
                d.detalle >= 1,
            );
            // Estrías de movimiento a los lados: está arrastrando.
            let vaiven = (tiempo_f * 2.2).sin();
            for lado in [-1.0_f32, 1.0] {
                for (j, y) in [0.055_f32, 0.125, 0.195].iter().enumerate() {
                    let alfa = (0.35 + 0.4 * (vaiven * lado * (1.0 - j as f32 * 0.25)).abs())
                        .clamp(0.0, 0.8);
                    let x0 = lado * (0.315 + j as f32 * 0.012);
                    d.linea(
                        (x0, *y),
                        (x0 + lado * 0.055, *y),
                        (t * 0.014).max(1.3),
                        ACENTO,
                        alfa,
                    );
                }
            }
        }
        Gesto::Rueda => {
            for (i, deriva) in [(2_usize, 0.0_f32), (3, 0.010)] {
                d.dedo_plegado(BASES[i].0, 0.008, ANCHOS[i] + 0.006, 0.126, deriva);
            }
            d.cadena(
                &[(-0.225, 0.225), (-0.100, 0.150), (0.045, 0.170)],
                &[0.112, 0.102],
                d.detalle >= 1,
            );
            // Arco con flecha girando a la derecha: el desplazamiento.
            let giro = tiempo_f * 2.6;
            let centro_arco = (0.335, -0.235);
            let radio = 0.105;
            d.arco(
                centro_arco.0,
                centro_arco.1,
                radio,
                radio,
                giro,
                giro + 4.1,
                (t * 0.024).max(1.7),
                ACENTO,
                0.95,
            );
            let fin = giro + 4.1;
            let punta = (
                centro_arco.0 + fin.cos() * radio,
                centro_arco.1 + fin.sin() * radio,
            );
            let tangente = (-fin.sin(), fin.cos());
            let normal = (fin.cos(), fin.sin());
            let flecha = vec![
                d.p(
                    punta.0 + tangente.0 * 0.058,
                    punta.1 + tangente.1 * 0.058,
                ),
                d.p(
                    punta.0 - tangente.0 * 0.030 + normal.0 * 0.046,
                    punta.1 - tangente.1 * 0.030 + normal.1 * 0.046,
                ),
                d.p(
                    punta.0 - tangente.0 * 0.030 - normal.0 * 0.046,
                    punta.1 - tangente.1 * 0.030 - normal.1 * 0.046,
                ),
            ];
            d.painter
                .add(Shape::convex_polygon(flecha, d.col(ACENTO, 1.0), Stroke::NONE));
            // Estela de puntos tras la flecha.
            for i in 1..=3 {
                let a = giro - i as f32 * 0.42;
                d.circulo(
                    centro_arco.0 + a.cos() * radio,
                    centro_arco.1 + a.sin() * radio,
                    0.011 - i as f32 * 0.002,
                    ACENTO,
                    0.55 - i as f32 * 0.13,
                );
            }
        }
        Gesto::Teclado => {
            // Fila de teclas sobre la palma y dedos tecleando encima, con
            // alturas alternas y onda de acento en la tecla pulsada.
            let separacion = [-0.045_f32, -0.015, 0.018, 0.055];
            let golpes: Vec<f32> = (0..4)
                .map(|i| {
                    let s = (tiempo * 7.0 + i as f64 * 1.9).sin() as f32;
                    (s * 0.5 + 0.5).powf(1.6)
                })
                .collect();
            for i in 0..4 {
                let x = BASES[i].0 + separacion[i] * 0.7;
                let tecla = egui::Rect::from_center_size(
                    d.p(x, 0.052),
                    Vec2::new(t * 0.104, t * 0.058),
                );
                d.painter.rect_filled(
                    tecla.expand(d.borde * 0.8),
                    Rounding::same(t * 0.020),
                    d.col(CONTORNO, 1.0),
                );
                let fondo = if golpes[i] > 0.75 { ACENTO_OSCURO } else { CONTORNO };
                d.painter
                    .rect_filled(tecla, Rounding::same(t * 0.016), d.col(fondo, 1.0));
                // Cara superior de la tecla y su letra (punto).
                let cara = egui::Rect::from_center_size(
                    d.p(x, 0.046),
                    Vec2::new(t * 0.086, t * 0.040),
                );
                let color_cara = if golpes[i] > 0.75 { ACENTO } else { GUANTE_MEDIO };
                d.painter
                    .rect_filled(cara, Rounding::same(t * 0.013), d.col(color_cara, 1.0));
                d.circulo(x, 0.046, 0.0085, CONTORNO, 0.75);
            }
            // Barra espaciadora bajo las teclas.
            let espacio = egui::Rect::from_center_size(d.p(0.035, 0.155), Vec2::new(t * 0.30, t * 0.052));
            d.painter.rect_filled(
                espacio.expand(d.borde * 0.8),
                Rounding::same(t * 0.022),
                d.col(CONTORNO, 1.0),
            );
            d.painter
                .rect_filled(espacio, Rounding::same(t * 0.018), d.col(GUANTE_MEDIO, 1.0));
            d.linea(
                (-0.085, 0.148),
                (0.155, 0.148),
                (t * 0.010).max(1.0),
                GUANTE_LUZ,
                0.8,
            );
            // Dedos en escorzo tecleando y pulgar sobre la barra.
            for i in 0..4 {
                let x = BASES[i].0;
                let s = separacion[i];
                let baja = golpes[i] * 0.022;
                let alto = [0.118_f32, 0.132, 0.126, 0.104][i];
                let puntos = [
                    (x, 0.045),
                    (x + s * 0.35, 0.045 - alto * 0.62 + baja * 0.4),
                    (x + s * 0.58, 0.045 - alto + baja * 0.7),
                    (x + s * 0.70, -0.008 + baja),
                ];
                d.cadena(&puntos, &[ANCHOS[i], ANCHOS[i] * 0.94, ANCHOS[i] * 0.90], false);
                // Yema grande en escorzo tocando la tecla.
                d.elipse(
                    puntos[3].0,
                    puntos[3].1 + 0.012,
                    ANCHOS[i] * 0.34,
                    ANCHOS[i] * 0.28,
                    GUANTE_MEDIO,
                    0.9,
                );
                if golpes[i] > 0.82 {
                    d.anillo(
                        x + s * 0.7,
                        0.030,
                        0.052,
                        (t * 0.012).max(1.0),
                        ACENTO,
                        0.75,
                    );
                }
            }
            d.cadena(
                &[(-0.205, 0.250), (-0.175, 0.185), (-0.085, 0.160)],
                &[0.110, 0.100],
                d.detalle >= 1,
            );
        }
        Gesto::Espera => {
            // Marca de pausa sobre la palma, en acento con luz.
            for dx in [-0.058_f32, 0.058] {
                let barra = egui::Rect::from_center_size(
                    d.p(dx, 0.145),
                    Vec2::new(t * 0.048, t * 0.165),
                );
                d.painter.rect_filled(
                    barra.expand(d.borde * 0.55),
                    Rounding::same(t * 0.026),
                    d.col(CONTORNO, 0.55),
                );
                d.painter
                    .rect_filled(barra, Rounding::same(t * 0.024), d.col(ACENTO_OSCURO, 0.92));
                d.linea(
                    (dx - 0.010, 0.085),
                    (dx - 0.010, 0.205),
                    (t * 0.011).max(1.0),
                    ACENTO_LUZ,
                    0.7,
                );
            }
        }
        Gesto::Mirar => {
            // Destellos de escaneo a los lados de la mano.
            let pulso = 0.5 + 0.5 * (tiempo_f * 2.4).sin();
            d.destello(-0.375, -0.215, 0.030 + pulso * 0.010, 0.55 + pulso * 0.35);
            d.destello(0.380, -0.140, 0.024 + (1.0 - pulso) * 0.010, 0.85 - pulso * 0.3);
            d.circulo(0.345, -0.285, 0.010, ACENTO, 0.7);
            d.circulo(-0.340, -0.075, 0.008, ACENTO, 0.55);
        }
        Gesto::Abierta | Gesto::Oculta => {}
    }

    // ---- Puño con banda de acento ----
    let mirada = if matches!(gesto, Gesto::Espera) {
        Vec2::ZERO
    } else if mirada.length() > 1.0 {
        mirada.normalized()
    } else {
        mirada
    };
    puno(&d, mirada);

    // ---- Ojos encima de la mano ----
    // En Mirar la mirada barre la pantalla; en Espera mira de frente.
    let mirada_ojos = if matches!(gesto, Gesto::Mirar) {
        let barrido = Vec2::new(
            (tiempo * 0.85).sin() as f32 * 0.55,
            (tiempo * 1.7).sin() as f32 * 0.14,
        );
        let suma = mirada + barrido;
        if suma.length() > 1.0 {
            suma.normalized()
        } else {
            suma
        }
    } else {
        mirada
    };
    let mut apertura = apertura_parpadeo(tiempo);
    // Expresión: ojos entrecerrados al agarrar/teclear, bien abiertos al mirar.
    apertura *= match gesto {
        Gesto::Agarrar => 0.86,
        Gesto::Teclado | Gesto::Pellizco => 0.93,
        _ => 1.0,
    };
    let (radio_x, radio_y, y_ojos) = if matches!(gesto, Gesto::Mirar) {
        (0.126, 0.132, -0.428)
    } else {
        (0.117, 0.123, -0.420)
    };
    // Cejas: (subida, enojo) por gesto; señalar levanta más la izquierda.
    let (ceja_izq, ceja_der) = match gesto {
        Gesto::Espera => ((0.020, 0.0), (0.020, 0.0)),
        Gesto::Mirar => ((0.026, 0.0), (0.026, 0.0)),
        Gesto::Agarrar => ((0.0, 0.030), (0.0, 0.030)),
        Gesto::Pellizco | Gesto::Teclado => ((0.004, 0.018), (0.004, 0.018)),
        Gesto::Senalar => ((0.030, 0.0), (0.010, 0.0)),
        Gesto::Rueda => ((0.012, 0.006), (0.012, 0.006)),
        _ => ((0.012, 0.0), (0.012, 0.0)),
    };
    ojo(&d, -0.150, y_ojos, radio_x, radio_y, mirada_ojos, apertura, -1.0, ceja_izq);
    ojo(&d, 0.150, y_ojos, radio_x, radio_y, mirada_ojos, apertura, 1.0, ceja_der);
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
