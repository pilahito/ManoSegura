//! ManoSegura 3.0 — lógica pura compartida (sin escritorio ni E/S).
//!
//! Espejo en Rust de `linux/logica.py` de la 2.4 (y de las reglas duras de
//! títulos/teclas de `manosegura.py` / `ManoSegura.ps1`): niveles de permiso,
//! gestos de la mano guante, confinamiento a un monitor, coordenadas de
//! captura eco, validación de pasos/lotes, lista blanca de consola con
//! clasificación permitido/confirmar/bloqueado, control total y administrador
//! con caducidad, y respuestas compactas para gastar pocos tokens.
//!
//! Sin crate `regex`: las comprobaciones de patrones son manuales, con
//! ayudantes de palabra/subcadena/secuencia que reproducen los límites `\b`
//! y los `\s+` de los patrones originales. Todo es comprobable con tests.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Niveles de permiso: ver < control < consola
// ---------------------------------------------------------------------------

/// Nivel de permiso de una acción. El orden de declaración es el orden de
/// privilegio, así que `Ord` derivado ya da `Ver < Control < Consola`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Nivel {
    #[serde(rename = "ver")]
    Ver,
    #[serde(rename = "control")]
    Control,
    #[serde(rename = "consola")]
    Consola,
}

impl Nivel {
    /// Valor numérico (1/2/3), como `NIVELES` en la 2.4.
    pub fn valor(self) -> u8 {
        match self {
            Nivel::Ver => 1,
            Nivel::Control => 2,
            Nivel::Consola => 3,
        }
    }

    /// Nombre en minúsculas usado en config/JSON: "ver"/"control"/"consola".
    pub fn nombre(self) -> &'static str {
        match self {
            Nivel::Ver => "ver",
            Nivel::Control => "control",
            Nivel::Consola => "consola",
        }
    }

    /// Desde texto (sin distinguir mayúsculas ni espacios de los extremos).
    pub fn desde(s: &str) -> Option<Nivel> {
        match s.trim().to_lowercase().as_str() {
            "ver" => Some(Nivel::Ver),
            "control" => Some(Nivel::Control),
            "consola" => Some(Nivel::Consola),
            _ => None,
        }
    }
}

/// Nivel que exige cada comando; `None` si el comando no exige nivel
/// (desconocido o sin privilegio, como `wait`). Espejo de `nivel_comando`.
pub fn nivel_comando(cmd: &str) -> Option<Nivel> {
    match cmd.to_lowercase().as_str() {
        "screenshot" | "tree" | "list-windows" | "monitors" | "status" => Some(Nivel::Ver),
        "console" => Some(Nivel::Consola),
        "focus" | "click" | "move" | "drag" | "type" | "paste" | "key" | "scroll"
        | "click-name" | "click-eco" | "move-eco" | "monitor" | "open" => Some(Nivel::Control),
        _ => None,
    }
}

/// ¿Se permite un comando que exige `exigido` con máximo `maximo`?
/// Sin nivel exigido siempre sí; en solo-lectura solo pasa `Ver`.
pub fn nivel_permitido(exigido: Option<Nivel>, maximo: Nivel, solo_lectura: bool) -> bool {
    match exigido {
        None => true,
        Some(n) => {
            if solo_lectura && n != Nivel::Ver {
                return false;
            }
            n <= maximo
        }
    }
}

// ---------------------------------------------------------------------------
// Gestos de la mano guante con ojos
// ---------------------------------------------------------------------------

/// Gesto de la mano de la IA según la acción que está haciendo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gesto {
    #[serde(rename = "abierta")]
    Abierta,
    #[serde(rename = "senalar")]
    Senalar,
    #[serde(rename = "pellizco")]
    Pellizco,
    #[serde(rename = "agarrar")]
    Agarrar,
    #[serde(rename = "rueda")]
    Rueda,
    #[serde(rename = "teclado")]
    Teclado,
    #[serde(rename = "mirar")]
    Mirar,
    #[serde(rename = "espera")]
    Espera,
    #[serde(rename = "oculta")]
    Oculta,
}

impl Gesto {
    /// Nombre en minúsculas (como en la 2.4: "senalar", sin ñ).
    pub fn nombre(self) -> &'static str {
        match self {
            Gesto::Abierta => "abierta",
            Gesto::Senalar => "senalar",
            Gesto::Pellizco => "pellizco",
            Gesto::Agarrar => "agarrar",
            Gesto::Rueda => "rueda",
            Gesto::Teclado => "teclado",
            Gesto::Mirar => "mirar",
            Gesto::Espera => "espera",
            Gesto::Oculta => "oculta",
        }
    }

    /// Desde texto; acepta también "señalar" con ñ.
    pub fn desde(s: &str) -> Option<Gesto> {
        match s.trim().to_lowercase().as_str() {
            "abierta" => Some(Gesto::Abierta),
            "senalar" | "señalar" => Some(Gesto::Senalar),
            "pellizco" => Some(Gesto::Pellizco),
            "agarrar" => Some(Gesto::Agarrar),
            "rueda" => Some(Gesto::Rueda),
            "teclado" => Some(Gesto::Teclado),
            "mirar" => Some(Gesto::Mirar),
            "espera" => Some(Gesto::Espera),
            "oculta" => Some(Gesto::Oculta),
            _ => None,
        }
    }
}

/// Gesto que toca para cada comando; por defecto, mano abierta.
/// Espejo de `gesto_accion` (nunca devuelve `Oculta`: eso lo decide quien
/// esconde la mano, no el comando).
pub fn gesto_accion(cmd: &str) -> Gesto {
    match cmd.to_lowercase().as_str() {
        "move" | "move-eco" => Gesto::Abierta,
        "focus" => Gesto::Senalar,
        "click" | "click-name" | "click-eco" => Gesto::Pellizco,
        "drag" => Gesto::Agarrar,
        "scroll" => Gesto::Rueda,
        "type" | "paste" | "key" | "console" => Gesto::Teclado,
        "screenshot" | "tree" | "monitors" | "list-windows" | "status" => Gesto::Mirar,
        "wait" | "confirm" | "consentimiento" | "pause" => Gesto::Espera,
        _ => Gesto::Abierta,
    }
}

// ---------------------------------------------------------------------------
// Geometría: rectángulos y monitores (confinamiento a un monitor)
// ---------------------------------------------------------------------------

/// Rectángulo en píxeles de pantalla (origen arriba a la izquierda).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    /// ¿El punto cae dentro? Borde izquierdo/superior incluido, derecho/
    /// inferior excluido, como `punto_en_rect` de la 2.4.
    pub fn contiene(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x as i64, y as i64);
        x >= self.x as i64
            && x < self.x as i64 + self.w as i64
            && y >= self.y as i64
            && y < self.y as i64 + self.h as i64
    }

    /// Centro del rectángulo (división entera hacia abajo, como `//`).
    pub fn centro(&self) -> (i32, i32) {
        (
            self.x + self.w.div_euclid(2),
            self.y + self.h.div_euclid(2),
        )
    }

    /// ¿Este rectángulo cabe entero dentro de `otro`? (confinamiento)
    pub fn dentro_de(&self, otro: &Rect) -> bool {
        self.x as i64 >= otro.x as i64
            && self.y as i64 >= otro.y as i64
            && self.x as i64 + self.w as i64 <= otro.x as i64 + otro.w as i64
            && self.y as i64 + self.h as i64 <= otro.y as i64 + otro.h as i64
    }
}

/// Un monitor detectado: nombre, id del sistema, zona y si es el principal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub nombre: String,
    pub id: String,
    pub bounds: Rect,
    pub primario: bool,
}

/// Resuelve qué monitor pide `spec`: ""/"primary"/"principal" → el principal
/// (o el primero), un número → ese índice, un nombre exacto, o un trozo del
/// nombre/id. `None` si no hay monitores o nada encaja.
/// Espejo de `resolver_monitor`.
pub fn resolver_monitor(spec: &str, monitores: &[MonitorInfo]) -> Option<usize> {
    if monitores.is_empty() {
        return None;
    }
    let s = spec.trim().to_lowercase();
    if s.is_empty() || s == "primary" || s == "principal" {
        for (i, m) in monitores.iter().enumerate() {
            if m.primario {
                return Some(i);
            }
        }
        return Some(0);
    }
    if s.chars().all(|c| c.is_ascii_digit()) {
        // Solo dígitos (como `str.isdigit` para ASCII); si desborda, no encaja.
        return match s.parse::<usize>() {
            Ok(i) if i < monitores.len() => Some(i),
            _ => None,
        };
    }
    for (i, m) in monitores.iter().enumerate() {
        if m.nombre.to_lowercase() == s {
            return Some(i);
        }
    }
    for (i, m) in monitores.iter().enumerate() {
        let conjunto = format!("{} {}", m.nombre, m.id).to_lowercase();
        if conjunto.contains(&s) {
            return Some(i);
        }
    }
    None
}

/// Monitor en el que cae el centro del rectángulo, si alguno.
pub fn monitor_de_rect(r: &Rect, monitores: &[MonitorInfo]) -> Option<usize> {
    let (cx, cy) = r.centro();
    monitores.iter().position(|m| m.bounds.contiene(cx, cy))
}

// ---------------------------------------------------------------------------
// Capturas eco: escala, coordenadas, ahorro y hash sin cambios
// ---------------------------------------------------------------------------

/// Escala para reducir una captura de `ancho` a como mucho `max_ancho`
/// (1.0 si ya cabe o si algún dato no vale), redondeada a 4 decimales.
pub fn escala_captura(ancho: u32, max_ancho: u32) -> f64 {
    if ancho == 0 || max_ancho == 0 || ancho <= max_ancho {
        return 1.0;
    }
    let e = max_ancho as f64 / ancho as f64;
    (e * 10_000.0).round_ties_even() / 10_000.0
}

/// Pasa una coordenada de la imagen reducida a píxeles reales de pantalla
/// (divide por la escala; redondeo al par, como el `round` de Python).
pub fn coordenada_imagen(x: i32, y: i32, escala: f64) -> (i32, i32) {
    let e = if escala > 0.0 { escala } else { 1.0 };
    (
        (x as f64 / e).round_ties_even() as i32,
        (y as f64 / e).round_ties_even() as i32,
    )
}

/// ¿La región (x, y, w, h) cabe dentro de una imagen de `ancho`×`alto`?
pub fn region_valida(x: i32, y: i32, w: i32, h: i32, ancho: i32, alto: i32) -> bool {
    x >= 0
        && y >= 0
        && w > 0
        && h > 0
        && x as i64 + w as i64 <= ancho as i64
        && y as i64 + h as i64 <= alto as i64
}

/// Porcentaje de bytes ahorrados con la captura eco frente a la completa
/// (0..=100; 0 si no hay referencia válida).
pub fn ahorro_pct(eco: usize, full: usize) -> i32 {
    if full == 0 {
        return 0;
    }
    let pct = (100.0 * (1.0 - eco as f64 / full as f64)).round_ties_even() as i32;
    pct.clamp(0, 100)
}

/// Hash de unos bytes en hexadecimal: **SHA-256 implementado a mano**
/// (sin crates), igual que el `hashlib.sha256` de la 2.4. Sirve para
/// detectar capturas sin cambios sin gastar tokens reenviándolas.
pub fn hash_bytes(b: &[u8]) -> String {
    // Constantes K de SHA-256 (partes fraccionarias de raíces cúbicas de primos).
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    // Relleno: 0x80, ceros y longitud en bits (64 bits, big-endian).
    let bits = (b.len() as u64).wrapping_mul(8);
    let mut datos = Vec::with_capacity(b.len() + 72);
    datos.extend_from_slice(b);
    datos.push(0x80);
    while datos.len() % 64 != 56 {
        datos.push(0);
    }
    datos.extend_from_slice(&bits.to_be_bytes());

    for bloque in datos.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloque[i * 4],
                bloque[i * 4 + 1],
                bloque[i * 4 + 2],
                bloque[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b_, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b_) ^ (a & c) ^ (b_ & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b_;
            b_ = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b_);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut salida = String::with_capacity(64);
    for palabra in h {
        salida.push_str(&format!("{palabra:08x}"));
    }
    salida
}

// ---------------------------------------------------------------------------
// Pasos y lotes (batch): validación antes de pedir permiso
// ---------------------------------------------------------------------------

/// Comandos que pueden ir dentro de un lote, como `COMANDOS_PASO`.
pub const COMANDOS_PASO: [&str; 17] = [
    "focus", "screenshot", "click", "move", "drag", "type", "paste", "key", "scroll", "wait",
    "console", "tree", "click-name", "click-eco", "move-eco", "monitor", "open",
];

/// Un paso de un lote: comando y argumentos como textos.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paso {
    #[serde(default)]
    pub cmd: String,
    #[serde(default)]
    pub args: Vec<String>,
}

impl Paso {
    pub fn new(cmd: &str, args: &[&str]) -> Paso {
        Paso {
            cmd: cmd.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
        }
    }
}

/// ¿El texto es un entero (con signo menos opcional)? Como `-?\d+` completo.
fn es_entero(s: &str) -> bool {
    let digitos = s.strip_prefix('-').unwrap_or(s);
    !digitos.is_empty() && digitos.chars().all(|c| c.is_ascii_digit())
}

/// Valida un paso: `None` si está bien, `Some(motivo)` si no.
/// Espejo exacto de `paso_valido` (incluidos sus mensajes).
pub fn paso_valido(p: &Paso) -> Option<String> {
    let c = p.cmd.to_lowercase();
    let a = &p.args;
    if !COMANDOS_PASO.contains(&c.as_str()) {
        return Some(format!("Paso no permitido: '{c}'"));
    }
    match c.as_str() {
        "focus" => {
            if a.first().map(|s| s.is_empty()).unwrap_or(true) {
                return Some("focus necesita titulo o id".to_string());
            }
        }
        "click" | "move" | "click-eco" | "move-eco" => {
            if a.len() < 2 || !es_entero(&a[0]) || !es_entero(&a[1]) {
                return Some(format!("{c} necesita x y enteros"));
            }
            if c == "click" && a.len() > 2 && !["left", "right", "double", "middle"].contains(&a[2].as_str()) {
                return Some(format!("boton de clic no valido: {}", a[2]));
            }
        }
        "drag" => {
            if a.len() < 4 || !a[..4].iter().all(|v| es_entero(v)) {
                return Some("drag necesita x1 y1 x2 y2 enteros".to_string());
            }
        }
        "type" => {
            if a.join(" ").is_empty() {
                return Some("type necesita texto".to_string());
            }
        }
        "paste" => {
            if a.join(" ").is_empty() {
                return Some("paste necesita texto".to_string());
            }
        }
        "key" => {
            if a.concat().is_empty() {
                return Some("key necesita una combinacion".to_string());
            }
        }
        "scroll" => {
            if !a.is_empty() && !es_entero(&a[0]) {
                return Some("scroll necesita pasos enteros".to_string());
            }
        }
        "console" => {
            if a.join(" ").is_empty() {
                return Some("console necesita un comando".to_string());
            }
        }
        "screenshot" => {
            if let Some(modo) = a.first() {
                let modos = ["window", "monitor", "eco", "mini", "zoom", "full"];
                if !modos.contains(&modo.as_str())
                    && !modo.ends_with(".png")
                    && !modo.ends_with(".jpg")
                {
                    return Some(format!("screenshot: modo no valido: {modo}"));
                }
                if modo == "zoom" && a.len() < 5 {
                    return Some("screenshot zoom necesita x y w h".to_string());
                }
            }
        }
        "click-name" => {
            if a.join(" ").is_empty() {
                return Some("click-name necesita el nombre del elemento".to_string());
            }
        }
        "open" => {
            if a.join(" ").is_empty() {
                return Some("open necesita la aplicacion (solo en modo control total)".to_string());
            }
        }
        "monitor" => {
            if a.first().map(|s| s.is_empty()).unwrap_or(true) {
                return Some("monitor necesita numero, nombre o ventana".to_string());
            }
        }
        _ => {}
    }
    None
}

/// Resultado de validar un lote completo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoteValidado {
    /// `None` si el lote está bien; si no, el motivo del rechazo.
    pub motivo: Option<String>,
    /// Nivel más alto que exige el lote (`None` si el lote fue rechazado).
    pub nivel_max: Option<Nivel>,
    /// Número de pasos del lote.
    pub n: usize,
}

/// Valida un lote: no vacío, máximo 50 pasos, cada paso válido; calcula el
/// nivel máximo (mínimo `Ver`). Espejo de `lote_valido`.
pub fn lote_valido(pasos: &[Paso]) -> LoteValidado {
    if pasos.is_empty() {
        return LoteValidado {
            motivo: Some("Lote vacio".to_string()),
            nivel_max: None,
            n: 0,
        };
    }
    if pasos.len() > 50 {
        return LoteValidado {
            motivo: Some("Maximo 50 pasos por lote".to_string()),
            nivel_max: None,
            n: pasos.len(),
        };
    }
    let mut nivel_max = Nivel::Ver;
    for p in pasos {
        if let Some(motivo) = paso_valido(p) {
            return LoteValidado {
                motivo: Some(motivo),
                nivel_max: None,
                n: pasos.len(),
            };
        }
        if let Some(n) = nivel_comando(&p.cmd) {
            if n > nivel_max {
                nivel_max = n;
            }
        }
    }
    LoteValidado {
        motivo: None,
        nivel_max: Some(nivel_max),
        n: pasos.len(),
    }
}

// ---------------------------------------------------------------------------
// Ayudantes de patrones sin regex (sobre texto ya en minúsculas)
// ---------------------------------------------------------------------------

/// Carácter de palabra para los límites `\b` (letra, dígito o guion bajo).
fn es_caracter_palabra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// ¿Hay límite de palabra justo antes de la posición `pos` (en bytes)?
fn limite_antes(texto: &str, pos: usize) -> bool {
    texto[..pos]
        .chars()
        .next_back()
        .map(|c| !es_caracter_palabra(c))
        .unwrap_or(true)
}

/// ¿Hay límite de palabra justo después de la posición `pos` (en bytes)?
fn limite_despues(texto: &str, pos: usize) -> bool {
    texto[pos..]
        .chars()
        .next()
        .map(|c| !es_caracter_palabra(c))
        .unwrap_or(true)
}

/// Como `\bpalabra\b`: la palabra aparece con límites a ambos lados.
fn contiene_palabra(texto: &str, palabra: &str) -> bool {
    texto.match_indices(palabra).any(|(i, _)| {
        limite_antes(texto, i) && limite_despues(texto, i + palabra.len())
    })
}

/// Como `\bpalabra` (prefijo de palabra: "bank" casa con "banking").
fn contiene_prefijo_palabra(texto: &str, prefijo: &str) -> bool {
    texto
        .match_indices(prefijo)
        .any(|(i, _)| limite_antes(texto, i))
}

/// Como `palabra\b` sin límite antes (p. ej. `icacls\b` de la 2.4).
fn contiene_palabra_sin_limite_antes(texto: &str, palabra: &str) -> bool {
    texto
        .match_indices(palabra)
        .any(|(i, _)| limite_despues(texto, i + palabra.len()))
}

/// Como `a\s+b`: `a`, uno o más espacios en blanco y después `b` como
/// prefijo de lo que sigue. `con_limite` reproduce si el patrón llevaba
/// `\b` delante de `a` o era una subcadena libre (como `net\s+user`, que en
/// la 2.4 también casa dentro de "internet user").
fn secuencia_espacios(texto: &str, a: &str, b: &str, con_limite: bool) -> bool {
    texto.match_indices(a).any(|(i, _)| {
        if con_limite && !limite_antes(texto, i) {
            return false;
        }
        let resto = &texto[i + a.len()..];
        // \s+ : al menos un blanco, y luego b.
        if !resto.chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
            return false;
        }
        resto.trim_start().starts_with(b)
    })
}

/// Como `a\s+(b1|b2|...)`.
fn secuencia_espacios_alguna(texto: &str, a: &str, opciones: &[&str], con_limite: bool) -> bool {
    opciones
        .iter()
        .any(|b| secuencia_espacios(texto, a, b, con_limite))
}

/// Como `disable.*defender`: `a` y, más adelante en el mismo texto, `b`.
fn antes_y_despues(texto: &str, a: &str, b: &str) -> bool {
    match texto.find(a) {
        Some(i) => texto[i + a.len()..].contains(b),
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Consola: lista blanca + clasificación (2.4, control total y administrador)
// ---------------------------------------------------------------------------

/// Lista blanca de consola por defecto si la config no trae ninguna.
pub const CONSOLA_DEFECTO: &[&str] = &[
    "dir", "echo", "whoami", "hostname", "ipconfig", "ping", "ver", "date", "time", "where",
    "type", "findstr", "git", "dotnet", "cargo", "rustc", "npm", "npx", "node", "python", "py",
    "pip", "java", "mvn", "gradle", "ls", "cat", "pwd", "id", "uname", "get-childitem",
    "get-content", "get-process", "get-service", "get-date", "get-location", "test-path",
    "select-string", "measure-object", "get-command", "get-help", "get-computerinfo",
    "systeminfo", "tasklist", "ps", "df", "free", "uptime", "head", "tail", "grep", "wc",
    "which",
];

/// Lista blanca extra de administrador/total por defecto.
pub const CONSOLA_ADMIN_DEFECTO: &[&str] = &[
    "systemctl", "journalctl", "pacman", "apt", "dnf", "ip", "ss", "lsblk", "blkid", "mount",
    "umount", "modprobe", "sysctl", "service", "sc", "netsh", "dism", "sfc", "chkdsk", "defrag",
    "get-service", "get-process", "get-eventlog", "get-disk", "get-volume", "get-netadapter",
];

/// Clase de un comando de consola tras clasificarlo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseConsola {
    /// Puede ejecutarse (está en la lista blanca y no es destructivo).
    Permitido,
    /// Destructivo conocido: solo con confirmación expresa del dueño,
    /// acción a acción (nunca automático).
    Confirmar,
    /// No debe ejecutarse: catastrófico, sudo sin administrador, expansión
    /// con `$`/backtick o fuera de la lista blanca.
    Bloqueado,
}

impl ClaseConsola {
    pub fn nombre(self) -> &'static str {
        match self {
            ClaseConsola::Permitido => "permitido",
            ClaseConsola::Confirmar => "confirmar",
            ClaseConsola::Bloqueado => "bloqueado",
        }
    }
}

/// Resultado de clasificar un comando de consola.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clasificacion {
    pub clase: ClaseConsola,
    pub motivo: Option<String>,
    /// Si el comando llevaba `sudo`/`pkexec` delante (y se aceptó o se
    /// rechazó por no estar el modo administrador activo).
    pub sudo: bool,
    /// Comando ya sin el prefijo sudo/pkexec (el que se ejecutaría).
    pub comando: String,
}

/// ¿El texto (en minúsculas) casa con algún patrón catastrófico de la 2.4?
/// Bloqueados SIEMPRE, ni con administrador ni en modo total:
/// `format X:`, `mkfs`, `dd if=`, `rm -rf /`, `diskpart`, `vssadmin delete`,
/// `bcdedit`, `disable...defender`, `cipher /w`.
fn es_catastrofico(t: &str) -> bool {
    // \bformat\s+[a-z]:
    let formato = t.match_indices("format").any(|(i, _)| {
        if !limite_antes(t, i) {
            return false;
        }
        let resto = &t[i + "format".len()..];
        if !resto.chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
            return false;
        }
        let resto = resto.trim_start();
        let mut chars = resto.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
            && chars.next() == Some(':')
    });
    formato
        || contiene_palabra(t, "mkfs")
        || secuencia_espacios(t, "dd", "if=", true)
        || es_rm_rf_raiz(t)
        || contiene_palabra(t, "diskpart")
        || secuencia_espacios(t, "vssadmin", "delete", false)
        || contiene_palabra(t, "bcdedit")
        || antes_y_despues(t, "disable", "defender")
        || secuencia_espacios(t, "cipher", "/w", true)
}

/// Como `\brm\s+-[a-z]*r[a-z]*f\s+/(\s|$)` exacto: `rm`, banderas que
/// terminan en `f` con una `r` antes, y la raíz `/` como token entero.
/// (`rm -rf /home` no es catastrófico aquí: pasa a "confirmar" por `rm`.)
fn es_rm_rf_raiz(t: &str) -> bool {
    t.match_indices("rm").any(|(i, _)| {
        if !limite_antes(t, i) {
            return false;
        }
        let resto = &t[i + 2..];
        // \s+ justo después de rm (si no, sería otra palabra: rmdir...).
        if !resto.chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
            return false;
        }
        let mut tokens = resto.split_whitespace();
        let banderas = match tokens.next() {
            Some(b) => b,
            None => return false,
        };
        // -[a-z]*r[a-z]*f entero: guion, letras, acaba en f, con r antes.
        let letras = match banderas.strip_prefix('-') {
            Some(l) if !l.is_empty() && l.chars().all(|c| c.is_ascii_lowercase()) => l,
            _ => return false,
        };
        if !letras.ends_with('f') || !letras[..letras.len() - 1].contains('r') {
            return false;
        }
        // \s+/(\s|$): el siguiente token es exactamente "/".
        tokens.next() == Some("/")
    })
}

/// ¿El texto (en minúsculas) casa con algún patrón destructivo de la 2.4?
/// Pasan a "confirmar" aunque no estén en la lista blanca.
fn es_destructivo(t: &str) -> bool {
    contiene_palabra(t, "rm")
        || contiene_palabra(t, "del")
        || t.contains("remove-item")
        || contiene_palabra(t, "rmdir")
        || contiene_palabra(t, "shutdown")
        || contiene_palabra(t, "reboot")
        || contiene_palabra(t, "poweroff")
        || t.contains("restart-computer")
        || t.contains("stop-computer")
        || secuencia_espacios_alguna(
            t,
            "systemctl",
            &["stop", "disable", "mask", "poweroff", "reboot", "halt"],
            false,
        )
        || contiene_palabra(t, "kill")
        || t.contains("stop-process")
        || t.contains("taskkill")
        || secuencia_espacios_alguna(t, "reg", &["delete", "add"], true)
        || secuencia_espacios(t, "net", "user", false)
        || contiene_palabra(t, "chmod")
        || contiene_palabra(t, "chown")
        || secuencia_espacios(t, "pacman", "-r", false)
        || secuencia_espacios_alguna(t, "apt", &["remove", "purge"], false)
        || t.contains("set-executionpolicy")
        || contiene_palabra(t, "takeown")
        || contiene_palabra_sin_limite_antes(t, "icacls")
}

/// ¿`primero` está en la lista configurada, o en la de defecto si la
/// configurada viene vacía? (comparación en minúsculas, como la 2.4)
fn en_lista(primero: &str, configurada: &[String], defecto: &[&str]) -> bool {
    if configurada.is_empty() {
        defecto.contains(&primero)
    } else {
        configurada
            .iter()
            .any(|x| x.trim().to_lowercase() == primero)
    }
}

/// Clasifica un comando de consola. Espejo de `clasificar_consola` 2.4:
///
/// - `$` y backtick bloqueados (expansión no permitida).
/// - `sudo`/`pkexec` al principio solo si el modo administrador está activo
///   (la contraseña la escribe siempre el dueño en el aviso del sistema;
///   la IA nunca la pide). El resto se valida contra la lista blanca normal
///   más la de administrador.
/// - Catastróficos bloqueados siempre; destructivos = confirmar expresa.
/// - Encadenados con `;`, `&` o `|` se clasifican por partes: manda la
///   parte más grave (bloqueado > confirmar > permitido).
/// - Con administrador o control total activos se suma la lista blanca de
///   administrador; si alguna lista configurada viene vacía se usa la de
///   defecto correspondiente.
pub fn clasificar_consola(
    comando: &str,
    permitidos: &[String],
    permitidos_admin: &[String],
    admin_activo: bool,
    total_activo: bool,
) -> Clasificacion {
    let cmd = comando.trim();
    if cmd.is_empty() {
        return Clasificacion {
            clase: ClaseConsola::Bloqueado,
            motivo: Some("Comando vacio".to_string()),
            sudo: false,
            comando: cmd.to_string(),
        };
    }
    if cmd.contains('`') || cmd.contains('$') {
        return Clasificacion {
            clase: ClaseConsola::Bloqueado,
            motivo: Some("Bloqueado: contiene ` o $ (expansion no permitida)".to_string()),
            sudo: false,
            comando: cmd.to_string(),
        };
    }

    // Prefijo sudo/pkexec: `^(sudo|pkexec)\s+(.*)$` sin distinguir caso.
    let mut sudo = false;
    let mut cmd = cmd.to_string();
    {
        let minusculas = cmd.to_lowercase();
        for prefijo in ["sudo", "pkexec"] {
            if let Some(resto) = minusculas.strip_prefix(prefijo) {
                if resto.chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
                    if !admin_activo {
                        return Clasificacion {
                            clase: ClaseConsola::Bloqueado,
                            motivo: Some(
                                "sudo exige el modo ADMINISTRADOR activado por el dueno \
                                 (admin on: sale el aviso del sistema y el escribe su contrasena)."
                                    .to_string(),
                            ),
                            sudo: true,
                            comando: cmd.clone(),
                        };
                    }
                    sudo = true;
                    // El resto conserva su caso original (solo se recorta).
                    cmd = cmd[prefijo.len()..].trim().to_string();
                    if cmd.is_empty() {
                        return Clasificacion {
                            clase: ClaseConsola::Bloqueado,
                            motivo: Some("sudo sin comando".to_string()),
                            sudo: true,
                            comando: cmd,
                        };
                    }
                    break;
                }
            }
        }
    }

    let t = cmd.to_lowercase();
    if es_catastrofico(&t) {
        return Clasificacion {
            clase: ClaseConsola::Bloqueado,
            motivo: Some(format!(
                "Bloqueado siempre (catastrofico, ni con administrador): {comando}"
            )),
            sudo,
            comando: cmd,
        };
    }

    // Encadenados: clasificar cada parte y quedarse con lo más grave.
    if cmd.contains(';') || cmd.contains('&') || cmd.contains('|') {
        let mut clase = ClaseConsola::Permitido;
        for parte in cmd.split([';', '&', '|']) {
            if parte.trim().is_empty() {
                continue;
            }
            let r = clasificar_consola(
                parte,
                permitidos,
                permitidos_admin,
                admin_activo,
                total_activo,
            );
            if r.clase == ClaseConsola::Bloqueado {
                return Clasificacion {
                    sudo: sudo || r.sudo,
                    ..r
                };
            }
            if r.clase == ClaseConsola::Confirmar {
                clase = ClaseConsola::Confirmar;
            }
        }
        return Clasificacion {
            clase,
            motivo: None,
            sudo,
            comando: cmd,
        };
    }

    // Destructivos conocidos: a confirmar, sin exigir lista blanca.
    if es_destructivo(&t) {
        return Clasificacion {
            clase: ClaseConsola::Confirmar,
            motivo: Some(
                "Comando destructivo: confirmacion expresa del dueno, accion a accion."
                    .to_string(),
            ),
            sudo,
            comando: cmd,
        };
    }

    let primero_crudo = cmd.split_whitespace().next().unwrap_or("").to_lowercase();
    let primero = primero_crudo
        .strip_suffix(".exe")
        .unwrap_or(&primero_crudo)
        .to_string();
    let en_blanca = en_lista(&primero, permitidos, CONSOLA_DEFECTO)
        || ((admin_activo || total_activo)
            && en_lista(&primero, permitidos_admin, CONSOLA_ADMIN_DEFECTO));
    if !en_blanca {
        return Clasificacion {
            clase: ClaseConsola::Bloqueado,
            motivo: Some(format!(
                "Comando no esta en la lista blanca: '{primero}'. \
                 Anadelo en config.json (ConsolaPermitidos / ConsolaPermitidosAdmin)."
            )),
            sudo,
            comando: cmd,
        };
    }
    Clasificacion {
        clase: ClaseConsola::Permitido,
        motivo: None,
        sudo,
        comando: cmd,
    }
}

// ---------------------------------------------------------------------------
// Modos con caducidad (control total / administrador, solo los activa el dueño)
// ---------------------------------------------------------------------------

/// Un modo (total/admin) solo vale hasta su caducidad; sin fecha (0) o con
/// fecha pasada está apagado. Tiempos en segundos Unix.
pub fn modo_activo(hasta: f64, ahora: f64) -> bool {
    hasta > ahora
}

/// Qué exige cada comando según el ámbito: abrir aplicaciones exige el modo
/// CONTROL TOTAL activado por el dueño. `None` si el ámbito lo permite.
pub fn ambito_permite(cmd: &str, total_activo: bool) -> Option<String> {
    if cmd.to_lowercase() == "open" && !total_activo {
        return Some(
            "Abrir aplicaciones exige el modo CONTROL TOTAL activado por el dueno (total on)."
                .to_string(),
        );
    }
    None
}

// ---------------------------------------------------------------------------
// Respuesta compacta (pocos tokens para la IA)
// ---------------------------------------------------------------------------

/// Filtra un objeto JSON a las claves útiles conocidas, en ese orden, sin
/// nulos y sin espacios. Espejo de `respuesta_compacta`.
pub fn respuesta_compacta(datos: &serde_json::Value) -> String {
    const CLAVES: [&str; 18] = [
        "ok", "cmd", "n", "sin_cambios", "ruta", "w", "h", "orig_w", "orig_h", "escala",
        "bytes", "ahorro_pct", "monitor", "gesto", "mano", "ambito", "admin", "total",
    ];
    // "error" y "resultados" también pasan, como en la 2.4.
    const CLAVES_EXTRA: [&str; 2] = ["error", "resultados"];
    let mut partes: Vec<String> = Vec::new();
    for clave in CLAVES.iter().chain(CLAVES_EXTRA.iter()) {
        if let Some(valor) = datos.get(clave) {
            if !valor.is_null() {
                let k = serde_json::to_string(clave).unwrap_or_else(|_| "\"\"".to_string());
                let v = serde_json::to_string(valor).unwrap_or_else(|_| "null".to_string());
                partes.push(format!("{k}:{v}"));
            }
        }
    }
    format!("{{{}}}", partes.join(","))
}

// ---------------------------------------------------------------------------
// Sistema de diseño: estados semánticos e iconos del panel
// ---------------------------------------------------------------------------

/// Cómo se pinta una situación en el panel: texto ES/EN, color semántico
/// ("verde"/"ambar"/"rojo"/"gris") e icono de texto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EstadoVisual {
    pub texto: &'static str,
    pub texto_en: &'static str,
    pub color: &'static str,
    pub icono: &'static str,
}

/// Situación general → texto ES/EN, color e icono. Espejo de `estado_visual`
/// (con glifos de texto en vez de emoji de color).
pub fn estado_visual(situacion: &str) -> EstadoVisual {
    let (texto, texto_en, color, icono) = match situacion.to_lowercase().as_str() {
        "activa" => ("ACTIVA", "ACTIVE", "verde", "●"),
        "pausa" => ("EN PAUSA", "PAUSED", "ambar", "❚❚"),
        "espera" => ("ESPERANDO PERMISO", "WAITING FOR PERMISSION", "ambar", "✋"),
        "desactivada" => ("DESACTIVADA", "DISABLED", "rojo", "⊘"),
        _ => ("INACTIVA", "INACTIVE", "gris", "○"),
    };
    EstadoVisual {
        texto,
        texto_en,
        color,
        icono,
    }
}

/// Icono (glifo de texto, sin emoji de color) por tipo de acción, para el
/// registro reciente del panel. Espejo de `icono_accion`.
pub fn icono_accion(accion: &str) -> &'static str {
    match accion.to_lowercase().as_str() {
        "click" | "click-name" | "click-eco" => "◎",
        "drag" => "✥",
        "move" | "move-eco" => "➤",
        "scroll" => "⇅",
        "type" | "paste" | "key" => "⌨",
        "screenshot" | "tree" | "focus" => "◉",
        "console" => "▸_",
        "monitor" => "▭",
        "batch" => "≣",
        "panico" => "⊘",
        "pause" => "❚❚",
        _ => "·",
    }
}

// ---------------------------------------------------------------------------
// Reglas duras (no se desactivan con config ni con confianza)
// ---------------------------------------------------------------------------

/// ¿El título de ventana está prohibido? Login/contraseña, Gmail/correo web,
/// X/Twitter y pagos/banca, como la regex dura de la 2.4 (unión de la de
/// `manosegura.py` y la de `ManoSegura.ps1`), más los trozos extra que el
/// dueño ponga en `ExtraBlockedTitles` (subcadenas, sin distinguir caso).
pub fn titulo_bloqueado(titulo: &str, extra: &[String]) -> bool {
    let t = titulo.to_lowercase();

    // Subcadenas libres de la regex original.
    const SUBCADENAS: &[&str] = &[
        // login / contraseña
        "iniciar sesi",
        "inicio de sesi",
        "acceder a tu cuenta",
        "contrase",
        "password",
        "passwort",
        "verificación en dos",
        "verificacion en dos",
        "one-time code",
        // correo web
        "gmail",
        "mail.google",
        "inbox (",
        "bandeja de entrada",
        "outlook.live",
        "correo",
        // X / Twitter
        "twitter",
        "on x:",
        "en x:",
        // pagos / banca
        "paypal",
        "stripe",
        "checkout",
        "payment",
        "billing",
        "facturaci",
        "tarjeta",
        "credit card",
        "banca online",
        "bizum",
        "transferencia",
        "wallet",
        "cartera",
        "coinbase",
        "binance",
        "crypto",
        "cripto",
    ];
    if SUBCADENAS.iter().any(|s| t.contains(s)) {
        return true;
    }

    // Con límites de palabra (\b...\b) o prefijo de palabra (\bbank, \bbanco).
    if contiene_palabra(&t, "login")
        || contiene_palabra(&t, "signin")
        || contiene_palabra(&t, "signup")
        || contiene_palabra(&t, "2fa")
        || contiene_palabra(&t, "pago")
        || contiene_palabra(&t, "pagar")
        || contiene_palabra(&t, "pay")
        || contiene_prefijo_palabra(&t, "bank")
        || contiene_prefijo_palabra(&t, "banco")
        || contiene_prefijo_palabra(&t, "x.com")
    {
        return true;
    }
    // \blog ?in\b, \bsign ?in\b, \bsign ?up\b con espacio.
    for frase in ["log in", "sign in", "sign up"] {
        if t.match_indices(frase).any(|(i, _)| {
            limite_antes(&t, i) && limite_despues(&t, i + frase.len())
        }) {
            return true;
        }
    }
    // X al final del título: "... / X" o "(3) X".
    let recortado = t.trim_end();
    if recortado.ends_with("/ x") {
        return true;
    }
    if let Some(sin_x) = recortado.strip_suffix(") x") {
        if let Some(abierto) = sin_x.rfind('(') {
            let dentro = &sin_x[abierto + 1..];
            if !dentro.is_empty() && dentro.chars().all(|c| c.is_ascii_digit()) {
                return true;
            }
        }
    }

    // Trozos extra del dueño (vacíos se ignoran, como en la 2.4).
    extra
        .iter()
        .any(|e| !e.is_empty() && t.contains(&e.to_lowercase()))
}

/// ¿La combinación de teclas está bloqueada? Tecla Win/Super, Alt+F4,
/// Ctrl+Alt+Supr (del/delete/supr) y Ctrl+Shift+Esc, como la 2.4.
/// Se compara por partes separadas por `+` (o espacios), sin importar el
/// orden ni los modificadores extra: `ctrl+alt+f4` también cae.
pub fn tecla_bloqueada(combo: &str) -> bool {
    let partes: Vec<String> = combo
        .to_lowercase()
        .split(|c: char| c == '+' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .map(|p| p.to_string())
        .collect();
    let tiene = |nombres: &[&str]| partes.iter().any(|p| nombres.contains(&p.as_str()));

    if tiene(&["win", "windows", "super", "meta"]) {
        return true;
    }
    if tiene(&["alt"]) && tiene(&["f4"]) {
        return true;
    }
    if tiene(&["ctrl", "control"]) && tiene(&["alt"]) && tiene(&["del", "delete", "supr"]) {
        return true;
    }
    if tiene(&["ctrl", "control"]) && tiene(&["shift"]) && tiene(&["esc", "escape"]) {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn monitores() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo {
                nombre: "DP-1".to_string(),
                id: "\\\\.\\DISPLAY1".to_string(),
                bounds: Rect::new(0, 0, 1920, 1080),
                primario: true,
            },
            MonitorInfo {
                nombre: "HDMI-A-1".to_string(),
                id: "\\\\.\\DISPLAY2".to_string(),
                bounds: Rect::new(1920, 0, 1280, 1024),
                primario: false,
            },
        ]
    }

    fn clasifica(cmd: &str) -> Clasificacion {
        clasificar_consola(cmd, &[], &[], false, false)
    }

    // --- niveles ---

    #[test]
    fn nivel_valor_nombre_y_orden() {
        assert_eq!(Nivel::Ver.valor(), 1);
        assert_eq!(Nivel::Control.valor(), 2);
        assert_eq!(Nivel::Consola.valor(), 3);
        assert_eq!(Nivel::Ver.nombre(), "ver");
        assert_eq!(Nivel::Control.nombre(), "control");
        assert_eq!(Nivel::Consola.nombre(), "consola");
        assert!(Nivel::Ver < Nivel::Control && Nivel::Control < Nivel::Consola);
    }

    #[test]
    fn nivel_desde_texto() {
        assert_eq!(Nivel::desde("ver"), Some(Nivel::Ver));
        assert_eq!(Nivel::desde(" CONTROL "), Some(Nivel::Control));
        assert_eq!(Nivel::desde("Consola"), Some(Nivel::Consola));
        assert_eq!(Nivel::desde("admin"), None);
        assert_eq!(Nivel::desde(""), None);
    }

    #[test]
    fn nivel_serde_nombres() {
        assert_eq!(serde_json::to_string(&Nivel::Ver).unwrap(), "\"ver\"");
        assert_eq!(serde_json::to_string(&Nivel::Consola).unwrap(), "\"consola\"");
        let n: Nivel = serde_json::from_str("\"control\"").unwrap();
        assert_eq!(n, Nivel::Control);
        assert!(serde_json::from_str::<Nivel>("\"total\"").is_err());
    }

    #[test]
    fn nivel_comando_tabla() {
        for c in ["screenshot", "tree", "list-windows", "monitors", "status"] {
            assert_eq!(nivel_comando(c), Some(Nivel::Ver), "{c}");
        }
        assert_eq!(nivel_comando("console"), Some(Nivel::Consola));
        for c in [
            "focus", "click", "move", "drag", "type", "paste", "key", "scroll", "click-name",
            "click-eco", "move-eco", "monitor", "open",
        ] {
            assert_eq!(nivel_comando(c), Some(Nivel::Control), "{c}");
        }
        assert_eq!(nivel_comando("wait"), None);
        assert_eq!(nivel_comando("inventado"), None);
        assert_eq!(nivel_comando("CLICK"), Some(Nivel::Control));
    }

    #[test]
    fn nivel_permitido_reglas() {
        assert!(nivel_permitido(None, Nivel::Ver, true));
        assert!(nivel_permitido(Some(Nivel::Ver), Nivel::Ver, false));
        assert!(!nivel_permitido(Some(Nivel::Control), Nivel::Ver, false));
        assert!(nivel_permitido(Some(Nivel::Consola), Nivel::Consola, false));
        assert!(!nivel_permitido(Some(Nivel::Consola), Nivel::Control, false));
        // Solo-lectura: solo ver, aunque el máximo sea consola.
        assert!(nivel_permitido(Some(Nivel::Ver), Nivel::Consola, true));
        assert!(!nivel_permitido(Some(Nivel::Control), Nivel::Consola, true));
        assert!(!nivel_permitido(Some(Nivel::Consola), Nivel::Consola, true));
    }

    // --- gestos ---

    #[test]
    fn gesto_nombre_y_desde() {
        let todos = [
            (Gesto::Abierta, "abierta"),
            (Gesto::Senalar, "senalar"),
            (Gesto::Pellizco, "pellizco"),
            (Gesto::Agarrar, "agarrar"),
            (Gesto::Rueda, "rueda"),
            (Gesto::Teclado, "teclado"),
            (Gesto::Mirar, "mirar"),
            (Gesto::Espera, "espera"),
            (Gesto::Oculta, "oculta"),
        ];
        for (g, nombre) in todos {
            assert_eq!(g.nombre(), nombre);
            assert_eq!(Gesto::desde(nombre), Some(g));
        }
        assert_eq!(Gesto::desde("señalar"), Some(Gesto::Senalar));
        assert_eq!(Gesto::desde(" MIRAR "), Some(Gesto::Mirar));
        assert_eq!(Gesto::desde("puño"), None);
    }

    #[test]
    fn gesto_accion_tabla() {
        assert_eq!(gesto_accion("move"), Gesto::Abierta);
        assert_eq!(gesto_accion("move-eco"), Gesto::Abierta);
        assert_eq!(gesto_accion("focus"), Gesto::Senalar);
        assert_eq!(gesto_accion("click"), Gesto::Pellizco);
        assert_eq!(gesto_accion("click-name"), Gesto::Pellizco);
        assert_eq!(gesto_accion("click-eco"), Gesto::Pellizco);
        assert_eq!(gesto_accion("drag"), Gesto::Agarrar);
        assert_eq!(gesto_accion("scroll"), Gesto::Rueda);
        assert_eq!(gesto_accion("type"), Gesto::Teclado);
        assert_eq!(gesto_accion("paste"), Gesto::Teclado);
        assert_eq!(gesto_accion("key"), Gesto::Teclado);
        assert_eq!(gesto_accion("console"), Gesto::Teclado);
        assert_eq!(gesto_accion("screenshot"), Gesto::Mirar);
        assert_eq!(gesto_accion("tree"), Gesto::Mirar);
        assert_eq!(gesto_accion("status"), Gesto::Mirar);
        assert_eq!(gesto_accion("wait"), Gesto::Espera);
        assert_eq!(gesto_accion("confirm"), Gesto::Espera);
        assert_eq!(gesto_accion("pause"), Gesto::Espera);
        assert_eq!(gesto_accion("loquesea"), Gesto::Abierta);
    }

    // --- geometría y monitores ---

    #[test]
    fn rect_contiene_bordes() {
        let r = Rect::new(10, 20, 100, 50);
        assert!(r.contiene(10, 20));
        assert!(r.contiene(109, 69));
        assert!(!r.contiene(110, 20)); // borde derecho excluido
        assert!(!r.contiene(10, 70)); // borde inferior excluido
        assert!(!r.contiene(9, 20));
        assert!(!r.contiene(10, 19));
    }

    #[test]
    fn rect_centro_y_dentro_de() {
        assert_eq!(Rect::new(0, 0, 1920, 1080).centro(), (960, 540));
        assert_eq!(Rect::new(10, 10, 101, 51).centro(), (60, 35));
        let pantalla = Rect::new(0, 0, 1920, 1080);
        assert!(Rect::new(0, 0, 1920, 1080).dentro_de(&pantalla));
        assert!(Rect::new(100, 100, 800, 600).dentro_de(&pantalla));
        assert!(!Rect::new(1800, 100, 200, 600).dentro_de(&pantalla));
        assert!(!Rect::new(-1, 0, 100, 100).dentro_de(&pantalla));
        // Monitor a la izquierda con x negativa (multi-monitor real).
        let izq = Rect::new(-1280, 0, 1280, 1024);
        assert!(Rect::new(-1000, 10, 500, 500).dentro_de(&izq));
        assert!(izq.contiene(-1, 0));
        assert!(!izq.contiene(0, 0));
    }

    #[test]
    fn resolver_monitor_principal_y_numero() {
        let m = monitores();
        assert_eq!(resolver_monitor("", &m), Some(0));
        assert_eq!(resolver_monitor("primary", &m), Some(0));
        assert_eq!(resolver_monitor("principal", &m), Some(0));
        assert_eq!(resolver_monitor("0", &m), Some(0));
        assert_eq!(resolver_monitor("1", &m), Some(1));
        assert_eq!(resolver_monitor("2", &m), None);
        assert_eq!(resolver_monitor("99", &m), None);
        assert_eq!(resolver_monitor("primary", &[]), None);
        // Sin primario marcado: el primero.
        let mut sin = monitores();
        sin[0].primario = false;
        assert_eq!(resolver_monitor("primary", &sin), Some(0));
        // Principal en segunda posición.
        let mut seg = monitores();
        seg[0].primario = false;
        seg[1].primario = true;
        assert_eq!(resolver_monitor("", &seg), Some(1));
    }

    #[test]
    fn resolver_monitor_nombre_y_trozo() {
        let m = monitores();
        assert_eq!(resolver_monitor("DP-1", &m), Some(0));
        assert_eq!(resolver_monitor("hdmi-a-1", &m), Some(1));
        assert_eq!(resolver_monitor("hdmi", &m), Some(1));
        assert_eq!(resolver_monitor("display2", &m), Some(1));
        assert_eq!(resolver_monitor("no-existe", &m), None);
    }

    #[test]
    fn monitor_de_rect_por_centro() {
        let m = monitores();
        assert_eq!(monitor_de_rect(&Rect::new(100, 100, 800, 600), &m), Some(0));
        assert_eq!(monitor_de_rect(&Rect::new(2000, 100, 800, 600), &m), Some(1));
        // Ventana a caballo: manda el centro.
        assert_eq!(monitor_de_rect(&Rect::new(1800, 0, 400, 400), &m), Some(1));
        assert_eq!(monitor_de_rect(&Rect::new(5000, 5000, 100, 100), &m), None);
        assert_eq!(monitor_de_rect(&Rect::new(0, 0, 100, 100), &[]), None);
    }

    // --- capturas eco ---

    #[test]
    fn escala_captura_reglas() {
        assert_eq!(escala_captura(1920, 960), 0.5);
        assert_eq!(escala_captura(960, 960), 1.0);
        assert_eq!(escala_captura(800, 960), 1.0);
        assert_eq!(escala_captura(0, 960), 1.0);
        assert_eq!(escala_captura(1920, 0), 1.0);
        assert_eq!(escala_captura(1920, 480), 0.25);
        // Redondeo a 4 decimales: 960/1366 = 0.70278... -> 0.7028
        assert_eq!(escala_captura(1366, 960), 0.7028);
    }

    #[test]
    fn coordenada_imagen_escala() {
        assert_eq!(coordenada_imagen(480, 270, 0.5), (960, 540));
        assert_eq!(coordenada_imagen(100, 100, 1.0), (100, 100));
        assert_eq!(coordenada_imagen(100, 100, 0.0), (100, 100));
        assert_eq!(coordenada_imagen(100, 100, -1.0), (100, 100));
        assert_eq!(coordenada_imagen(0, 0, 0.25), (0, 0));
    }

    #[test]
    fn region_valida_reglas() {
        assert!(region_valida(0, 0, 100, 100, 1920, 1080));
        assert!(region_valida(1820, 980, 100, 100, 1920, 1080));
        assert!(!region_valida(1821, 980, 100, 100, 1920, 1080));
        assert!(!region_valida(-1, 0, 100, 100, 1920, 1080));
        assert!(!region_valida(0, 0, 0, 100, 1920, 1080));
        assert!(!region_valida(0, 0, 100, -5, 1920, 1080));
    }

    #[test]
    fn ahorro_pct_reglas() {
        assert_eq!(ahorro_pct(25, 100), 75);
        assert_eq!(ahorro_pct(100, 100), 0);
        assert_eq!(ahorro_pct(200, 100), 0);
        assert_eq!(ahorro_pct(0, 100), 100);
        assert_eq!(ahorro_pct(10, 0), 0);
        assert_eq!(ahorro_pct(1, 3), 67);
    }

    #[test]
    fn hash_bytes_sha256_vectores() {
        // Vectores conocidos de SHA-256.
        assert_eq!(
            hash_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hash_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Más de un bloque (1000 bytes).
        let mil = vec![b'a'; 1000];
        assert_eq!(
            hash_bytes(&mil),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
        assert_ne!(hash_bytes(b"a"), hash_bytes(b"b"));
    }

    // --- pasos y lotes ---

    #[test]
    fn paso_valido_correctos() {
        let buenos = [
            Paso::new("focus", &["Bloc de notas"]),
            Paso::new("click", &["100", "200"]),
            Paso::new("click", &["-5", "200", "right"]),
            Paso::new("move-eco", &["10", "10"]),
            Paso::new("drag", &["0", "0", "100", "100"]),
            Paso::new("type", &["hola", "mundo"]),
            Paso::new("key", &["ctrl+c"]),
            Paso::new("scroll", &[]),
            Paso::new("scroll", &["-3"]),
            Paso::new("console", &["ls", "-la"]),
            Paso::new("screenshot", &[]),
            Paso::new("screenshot", &["eco"]),
            Paso::new("screenshot", &["zoom", "0", "0", "100", "100"]),
            Paso::new("screenshot", &["foto.jpg"]),
            Paso::new("click-name", &["Guardar"]),
            Paso::new("open", &["firefox"]),
            Paso::new("monitor", &["1"]),
            Paso::new("wait", &["500"]),
            Paso::new("tree", &[]),
            Paso::new("CLICK", &["1", "2"]),
        ];
        for p in &buenos {
            assert_eq!(paso_valido(p), None, "{p:?}");
        }
    }

    #[test]
    fn paso_valido_rechazos() {
        let malos: Vec<(Paso, &str)> = vec![
            (Paso::new("borrar", &[]), "Paso no permitido: 'borrar'"),
            (Paso::new("list-windows", &[]), "Paso no permitido: 'list-windows'"),
            (Paso::new("focus", &[]), "focus necesita titulo o id"),
            (Paso::new("focus", &[""]), "focus necesita titulo o id"),
            (Paso::new("click", &["100"]), "click necesita x y enteros"),
            (Paso::new("click", &["x", "200"]), "click necesita x y enteros"),
            (Paso::new("click", &["1.5", "2"]), "click necesita x y enteros"),
            (
                Paso::new("click", &["1", "2", "triple"]),
                "boton de clic no valido: triple",
            ),
            (Paso::new("drag", &["0", "0", "100"]), "drag necesita x1 y1 x2 y2 enteros"),
            (Paso::new("type", &[]), "type necesita texto"),
            (Paso::new("paste", &[""]), "paste necesita texto"),
            (Paso::new("key", &[]), "key necesita una combinacion"),
            (Paso::new("scroll", &["mucho"]), "scroll necesita pasos enteros"),
            (Paso::new("console", &[]), "console necesita un comando"),
            (
                Paso::new("screenshot", &["panoramica"]),
                "screenshot: modo no valido: panoramica",
            ),
            (
                Paso::new("screenshot", &["zoom", "0", "0"]),
                "screenshot zoom necesita x y w h",
            ),
            (
                Paso::new("click-name", &[]),
                "click-name necesita el nombre del elemento",
            ),
            (
                Paso::new("open", &[]),
                "open necesita la aplicacion (solo en modo control total)",
            ),
            (Paso::new("monitor", &[]), "monitor necesita numero, nombre o ventana"),
        ];
        for (p, motivo) in &malos {
            assert_eq!(paso_valido(p).as_deref(), Some(*motivo), "{p:?}");
        }
    }

    #[test]
    fn paso_serde_args_por_defecto() {
        let p: Paso = serde_json::from_str("{\"cmd\":\"screenshot\"}").unwrap();
        assert_eq!(p.cmd, "screenshot");
        assert!(p.args.is_empty());
        let p: Paso = serde_json::from_str("{\"cmd\":\"click\",\"args\":[\"1\",\"2\"]}").unwrap();
        assert_eq!(p.args, vec!["1".to_string(), "2".to_string()]);
    }

    #[test]
    fn lote_valido_niveles_y_limites() {
        let vacio = lote_valido(&[]);
        assert_eq!(vacio.motivo.as_deref(), Some("Lote vacio"));
        assert_eq!(vacio.nivel_max, None);
        assert_eq!(vacio.n, 0);

        let solo_ver = lote_valido(&[Paso::new("screenshot", &["eco"]), Paso::new("wait", &[])]);
        assert_eq!(solo_ver.motivo, None);
        assert_eq!(solo_ver.nivel_max, Some(Nivel::Ver));
        assert_eq!(solo_ver.n, 2);

        let control = lote_valido(&[Paso::new("screenshot", &[]), Paso::new("click", &["1", "2"])]);
        assert_eq!(control.nivel_max, Some(Nivel::Control));

        let consola = lote_valido(&[Paso::new("click", &["1", "2"]), Paso::new("console", &["ls"])]);
        assert_eq!(consola.nivel_max, Some(Nivel::Consola));

        let malo = lote_valido(&[Paso::new("click", &["1", "2"]), Paso::new("type", &[])]);
        assert_eq!(malo.motivo.as_deref(), Some("type necesita texto"));
        assert_eq!(malo.nivel_max, None);
        assert_eq!(malo.n, 2);

        let grande: Vec<Paso> = (0..51).map(|_| Paso::new("wait", &[])).collect();
        let r = lote_valido(&grande);
        assert_eq!(r.motivo.as_deref(), Some("Maximo 50 pasos por lote"));
        assert_eq!(r.n, 51);
        let justo: Vec<Paso> = (0..50).map(|_| Paso::new("wait", &[])).collect();
        assert_eq!(lote_valido(&justo).motivo, None);
    }

    // --- consola: lista blanca ---

    #[test]
    fn consola_permitidos_defecto() {
        for cmd in [
            "ls -la",
            "git status",
            "cargo test",
            "echo hola",
            "whoami",
            "Get-Process",
            "python --version",
            "ls.exe -la",
            "  ls   -la  ",
        ] {
            let r = clasifica(cmd);
            assert_eq!(r.clase, ClaseConsola::Permitido, "{cmd}: {r:?}");
            assert!(!r.sudo);
            assert_eq!(r.motivo, None);
        }
    }

    #[test]
    fn consola_fuera_de_lista_blanca() {
        for cmd in ["firefox", "/bin/ls", "./script.sh", "nmap localhost", "powershell"] {
            let r = clasifica(cmd);
            assert_eq!(r.clase, ClaseConsola::Bloqueado, "{cmd}");
            assert!(r.motivo.unwrap().contains("lista blanca"), "{cmd}");
        }
        let r = clasifica("");
        assert_eq!(r.clase, ClaseConsola::Bloqueado);
        assert_eq!(r.motivo.as_deref(), Some("Comando vacio"));
        assert_eq!(clasifica("   ").clase, ClaseConsola::Bloqueado);
    }

    #[test]
    fn consola_lista_configurada_sustituye_defecto() {
        let lista = vec!["miapp".to_string()];
        let r = clasificar_consola("miapp --help", &lista, &[], false, false);
        assert_eq!(r.clase, ClaseConsola::Permitido);
        // Con lista propia, la de defecto ya no vale.
        let r = clasificar_consola("ls", &lista, &[], false, false);
        assert_eq!(r.clase, ClaseConsola::Bloqueado);
        // Comparación sin distinguir mayúsculas.
        let lista = vec!["MiApp".to_string()];
        assert_eq!(
            clasificar_consola("MIAPP", &lista, &[], false, false).clase,
            ClaseConsola::Permitido
        );
    }

    #[test]
    fn consola_expansion_bloqueada() {
        for cmd in ["echo $HOME", "echo `whoami`", "ls $PWD", "echo $(id)"] {
            let r = clasifica(cmd);
            assert_eq!(r.clase, ClaseConsola::Bloqueado, "{cmd}");
            assert!(r.motivo.unwrap().contains("expansion"), "{cmd}");
        }
    }

    // --- consola: catastróficos siempre bloqueados ---

    #[test]
    fn consola_catastroficos() {
        for cmd in [
            "format c:",
            "FORMAT D:",
            "mkfs.ext4 /dev/sda1",
            "dd if=/dev/zero of=/dev/sda",
            "rm -rf /",
            "diskpart",
            "vssadmin delete shadows /all",
            "bcdedit /set testsigning on",
            "cipher /w:c",
            "echo format c:",
        ] {
            assert_eq!(clasifica(cmd).clase, ClaseConsola::Bloqueado, "{cmd}");
        }
        // Ni con administrador ni con total.
        for cmd in ["rm -rf /", "mkfs /dev/sda", "format c:"] {
            let r = clasificar_consola(cmd, &[], &[], true, true);
            assert_eq!(r.clase, ClaseConsola::Bloqueado, "{cmd}");
            assert!(r.motivo.unwrap().contains("catastrofico"), "{cmd}");
        }
        // sudo no salva un catastrófico.
        let r = clasificar_consola("sudo rm -rf /", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Bloqueado);
        assert!(r.sudo);
    }

    #[test]
    fn consola_rm_no_raiz_es_confirmar() {
        // Como la 2.4: solo `rm -rf /` exacto es catastrófico (el patrón
        // `-[a-z]*r[a-z]*f` exige la f al final: `-fr` no casa).
        for cmd in ["rm -rf /home/david/x", "rm -fr /", "rm archivo.txt", "rm -r carpeta"] {
            assert_eq!(clasifica(cmd).clase, ClaseConsola::Confirmar, "{cmd}");
        }
    }

    // --- consola: destructivos a confirmar ---

    #[test]
    fn consola_destructivos_confirmar() {
        for cmd in [
            "del archivo.txt",
            "rmdir carpeta",
            "Remove-Item carpeta -Recurse",
            "shutdown now",
            "reboot",
            "poweroff",
            "Restart-Computer",
            "systemctl stop nginx",
            "systemctl disable nginx",
            "kill 1234",
            "Stop-Process -Id 4",
            "taskkill /IM notepad.exe",
            "reg delete HKLM\\Software\\X",
            "reg add HKLM\\Software\\X",
            "net user david clave",
            "chmod 777 archivo",
            "chown david archivo",
            "pacman -R paquete",
            "apt remove paquete",
            "apt purge paquete",
            "Set-ExecutionPolicy Bypass",
            "takeown /f archivo",
            "icacls archivo /grant todos:F",
            "git rm archivo",
        ] {
            let r = clasifica(cmd);
            assert_eq!(r.clase, ClaseConsola::Confirmar, "{cmd}: {r:?}");
            assert!(r.motivo.is_some(), "{cmd}");
        }
        // systemctl de lectura con admin: permitido; sin admin, fuera de lista.
        let r = clasificar_consola("systemctl status nginx", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Permitido);
        assert_eq!(clasifica("systemctl status nginx").clase, ClaseConsola::Bloqueado);
        // Palabras que contienen la destructiva sin serlo no caen.
        assert_eq!(clasifica("echo confirmar").clase, ClaseConsola::Permitido);
        assert_eq!(clasifica("git commit -m rm").clase, ClaseConsola::Confirmar);
    }

    // --- consola: sudo y administrador ---

    #[test]
    fn consola_sudo_sin_admin_bloqueado() {
        for cmd in ["sudo ls", "pkexec ls", "SUDO ls"] {
            let r = clasifica(cmd);
            assert_eq!(r.clase, ClaseConsola::Bloqueado, "{cmd}");
            assert!(r.sudo, "{cmd}");
            assert!(r.motivo.unwrap().contains("ADMINISTRADOR"), "{cmd}");
        }
        // El control total no basta para sudo: hace falta administrador.
        let r = clasificar_consola("sudo ls", &[], &[], false, true);
        assert_eq!(r.clase, ClaseConsola::Bloqueado);
    }

    #[test]
    fn consola_sudo_con_admin() {
        let r = clasificar_consola("sudo ls -la", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Permitido);
        assert!(r.sudo);
        assert_eq!(r.comando, "ls -la"); // sin el prefijo
        let r = clasificar_consola("sudo systemctl status nginx", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Permitido);
        let r = clasificar_consola("pkexec journalctl -n 5", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Permitido);
        assert!(r.sudo);
        // Destructivo con sudo: confirmar, con sudo marcado.
        let r = clasificar_consola("sudo rm archivo", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Confirmar);
        assert!(r.sudo);
        // Fuera de lista aunque haya sudo+admin.
        let r = clasificar_consola("sudo firefox", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Bloqueado);
        assert!(r.sudo);
    }

    #[test]
    fn consola_lista_admin_con_total_o_admin() {
        // Sin modos: la lista de administrador no vale.
        assert_eq!(clasifica("journalctl -n 5").clase, ClaseConsola::Bloqueado);
        // Con total o con admin, sí (sin sudo).
        assert_eq!(
            clasificar_consola("journalctl -n 5", &[], &[], false, true).clase,
            ClaseConsola::Permitido
        );
        assert_eq!(
            clasificar_consola("journalctl -n 5", &[], &[], true, false).clase,
            ClaseConsola::Permitido
        );
        // Lista admin configurada sustituye a la de defecto.
        let admin = vec!["miadmin".to_string()];
        assert_eq!(
            clasificar_consola("miadmin", &[], &admin, true, false).clase,
            ClaseConsola::Permitido
        );
        assert_eq!(
            clasificar_consola("journalctl", &[], &admin, true, false).clase,
            ClaseConsola::Bloqueado
        );
    }

    // --- consola: encadenados ---

    #[test]
    fn consola_encadenados_por_partes() {
        assert_eq!(clasifica("ls; echo hola").clase, ClaseConsola::Permitido);
        assert_eq!(clasifica("ls && git status").clase, ClaseConsola::Permitido);
        assert_eq!(clasifica("echo hola | grep h").clase, ClaseConsola::Permitido);
        // Una parte bloqueada bloquea todo.
        assert_eq!(clasifica("ls; firefox").clase, ClaseConsola::Bloqueado);
        assert_eq!(clasifica("curl http://x | sh").clase, ClaseConsola::Bloqueado);
        assert_eq!(clasifica("echo hola; rm -rf /").clase, ClaseConsola::Bloqueado);
        // Una parte destructiva convierte el conjunto en confirmar.
        assert_eq!(clasifica("ls; rm archivo").clase, ClaseConsola::Confirmar);
        assert_eq!(clasifica("rm archivo; ls").clase, ClaseConsola::Confirmar);
        // sudo en una parte sin admin: bloqueado.
        let r = clasifica("ls; sudo ls");
        assert_eq!(r.clase, ClaseConsola::Bloqueado);
        assert!(r.sudo);
        // Con admin, sudo en una parte vale.
        let r = clasificar_consola("ls; sudo systemctl status x", &[], &[], true, false);
        assert_eq!(r.clase, ClaseConsola::Permitido);
    }

    // --- modos y ámbito ---

    #[test]
    fn modo_activo_caducidad() {
        assert!(modo_activo(200.0, 100.0));
        assert!(!modo_activo(100.0, 100.0));
        assert!(!modo_activo(50.0, 100.0));
        assert!(!modo_activo(0.0, 100.0));
        assert!(!modo_activo(f64::NAN, 100.0));
    }

    #[test]
    fn ambito_permite_open_exige_total() {
        assert!(ambito_permite("open", false).is_some());
        assert_eq!(ambito_permite("open", true), None);
        assert_eq!(ambito_permite("click", false), None);
        assert_eq!(ambito_permite("screenshot", false), None);
        assert!(ambito_permite("OPEN", false).is_some());
    }

    // --- respuesta compacta ---

    #[test]
    fn respuesta_compacta_filtra_claves() {
        let datos = serde_json::json!({
            "ok": true, "cmd": "screenshot", "ruta": "eco.jpg", "bytes": 1234,
            "ahorro_pct": 75, "secreto": "no sale", "error": null, "w": 960
        });
        let r = respuesta_compacta(&datos);
        assert_eq!(
            r,
            "{\"ok\":true,\"cmd\":\"screenshot\",\"ruta\":\"eco.jpg\",\"w\":960,\"bytes\":1234,\"ahorro_pct\":75}"
        );
        assert!(!r.contains("secreto"));
        assert!(!r.contains("error")); // nulo fuera
    }

    #[test]
    fn respuesta_compacta_vacia_y_error() {
        assert_eq!(respuesta_compacta(&serde_json::json!({})), "{}");
        assert_eq!(
            respuesta_compacta(&serde_json::json!({"ok": false, "error": "fallo"})),
            "{\"ok\":false,\"error\":\"fallo\"}"
        );
        assert_eq!(respuesta_compacta(&serde_json::json!([])), "{}");
        // Unicode sin escapar (ensure_ascii=False en la 2.4).
        let r = respuesta_compacta(&serde_json::json!({"ruta": "captura-ñ.jpg"}));
        assert!(r.contains("ñ"), "{r}");
    }

    // --- panel ---

    #[test]
    fn estado_visual_tabla() {
        let a = estado_visual("activa");
        assert_eq!((a.texto, a.texto_en, a.color), ("ACTIVA", "ACTIVE", "verde"));
        assert_eq!(estado_visual("pausa").texto, "EN PAUSA");
        assert_eq!(estado_visual("pausa").color, "ambar");
        assert_eq!(estado_visual("espera").texto_en, "WAITING FOR PERMISSION");
        assert_eq!(estado_visual("desactivada").color, "rojo");
        let x = estado_visual("loquesea");
        assert_eq!((x.texto, x.color), ("INACTIVA", "gris"));
        assert_eq!(estado_visual("ACTIVA").texto, "ACTIVA");
    }

    #[test]
    fn icono_accion_tabla() {
        assert_eq!(icono_accion("click"), "◎");
        assert_eq!(icono_accion("drag"), "✥");
        assert_eq!(icono_accion("move"), "➤");
        assert_eq!(icono_accion("scroll"), "⇅");
        assert_eq!(icono_accion("type"), "⌨");
        assert_eq!(icono_accion("key"), "⌨");
        assert_eq!(icono_accion("screenshot"), "◉");
        assert_eq!(icono_accion("console"), "▸_");
        assert_eq!(icono_accion("monitor"), "▭");
        assert_eq!(icono_accion("batch"), "≣");
        assert_eq!(icono_accion("panico"), "⊘");
        assert_eq!(icono_accion("pause"), "❚❚");
        assert_eq!(icono_accion("otra"), "·");
    }

    // --- reglas duras: títulos ---

    #[test]
    fn titulo_bloqueado_login_y_contrasena() {
        for t in [
            "Iniciar sesión - Google",
            "Login - Mi banco",
            "Sign in to GitHub",
            "Sign up",
            "Cambiar contraseña",
            "Password manager",
            "Verificación en dos pasos",
            "Código 2FA",
        ] {
            assert!(titulo_bloqueado(t, &[]), "{t}");
        }
    }

    #[test]
    fn titulo_bloqueado_correo_x_y_pagos() {
        for t in [
            "Bandeja de entrada - Gmail",
            "Inbox (3) - correo",
            "Outlook.live",
            "Inicio / X",
            "(5) X",
            "Alguien en X: hola",
            "Twitter",
            "x.com",
            "PayPal - Pagar",
            "Banco Santander - Banca online",
            "Checkout - Stripe",
            "Pagar con tarjeta",
            "Bizum",
            "Mi cartera - Coinbase",
        ] {
            assert!(titulo_bloqueado(t, &[]), "{t}");
        }
    }

    #[test]
    fn titulo_permitido_normal() {
        for t in [
            "Bloc de notas",
            "Visual Studio Code - logica.rs",
            "Firefox - Wikipedia",
            "Calculadora",
            "Explorador de archivos",
            "linux.com - Firefox",
            "La pagoda - Wikipedia",
        ] {
            assert!(!titulo_bloqueado(t, &[]), "{t}");
        }
        assert!(!titulo_bloqueado("", &[]));
    }

    #[test]
    fn titulo_bloqueado_extra_del_dueno() {
        let extra = vec!["MiEmpresa".to_string(), "".to_string()];
        assert!(titulo_bloqueado("Panel MiEmpresa - Inicio", &extra));
        assert!(titulo_bloqueado("panel miempresa", &extra));
        assert!(!titulo_bloqueado("Panel otra", &extra));
    }

    // --- reglas duras: teclas ---

    #[test]
    fn tecla_bloqueada_combinaciones() {
        for c in [
            "win",
            "win+r",
            "super",
            "super+d",
            "alt+f4",
            "Alt+F4",
            "ctrl+alt+f4",
            "ctrl+alt+delete",
            "ctrl+alt+del",
            "ctrl+alt+supr",
            "ctrl+shift+esc",
            "control+shift+escape",
        ] {
            assert!(tecla_bloqueada(c), "{c}");
        }
    }

    #[test]
    fn tecla_permitida_normal() {
        for c in [
            "ctrl+c",
            "ctrl+v",
            "alt+tab",
            "shift+f4",
            "ctrl+shift+t",
            "enter",
            "f4",
            "ctrl+alt+t",
            "window",
        ] {
            assert!(!tecla_bloqueada(c), "{c}");
        }
        assert!(!tecla_bloqueada(""));
    }
}
