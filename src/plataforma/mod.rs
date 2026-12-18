//! Capa de plataforma de ManoSegura 3.0 (todo en Rust).
//!
//! - Linux: herramientas del sistema invocadas con argumentos fijos y sin
//!   shell (`hyprctl`/`grim`/`ydotool` en Hyprland/Wayland,
//!   `xdotool`/`maim`/`xrandr` en X11, `zenity`/`kdialog` para el
//!   consentimiento, `pkexec`/`sudo` para administrador). Si falta una
//!   herramienta se devuelve un error en español con el comando de
//!   instalación sugerido; ManoSegura nunca instala nada automáticamente.
//! - Windows: FFI Win32 declarada a mano en Rust (`user32`/`gdi32`/
//!   `shell32`/`advapi32`/`kernel32`), sin crate `windows` y sin PowerShell.
//! - Otro sistema: todo devuelve «no disponible en este entorno» y el
//!   consentimiento es siempre `false` (nunca se finge un permiso).
//!
//! Convenciones comunes:
//! - Coordenadas absolutas del escritorio virtual (pueden ser negativas en
//!   monitores a la izquierda/arriba del primario).
//! - `rueda`: `pasos > 0` desplaza hacia abajo; `pasos < 0`, hacia arriba.
//! - `mover_mano` solo actualiza la posición lógica de la mano de la IA:
//!   nunca mueve el ratón real del usuario. El clic/arrastre/rueda reales
//!   usan el cursor del sistema un instante y lo restauran donde el sistema
//!   lo permite (Windows y X11 sí; Wayland no expone la posición del cursor
//!   del usuario, así que allí la restauración no está garantizada).
//! - Ninguna función lee, guarda ni pasa contraseñas: la contraseña solo se
//!   escribe en el aviso del sistema operativo (UAC / polkit / sudo).
//! - Los errores son honestos: «Sin verificar» / «no disponible en este
//!   entorno» cuando algo no se puede hacer o comprobar de verdad.

use crate::logica::Rect;
use serde::Serialize;

/// Una ventana visible del escritorio.
#[derive(Clone, Debug, Serialize)]
pub struct VentanaInfo {
    /// Identificador opaco de la plataforma (dirección Hyprland, id X11 o
    /// HWND en Windows). Solo vale para pasarlo de vuelta a `enfocar`.
    pub id: String,
    pub titulo: String,
    pub rect: Rect,
    /// Índice en la lista de `monitores()` del monitor que contiene el
    /// centro de la ventana, si se pudo determinar.
    pub monitor: Option<usize>,
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod otro {
    //! Respaldo honesto para sistemas sin implementación: nada se finge.
    use super::VentanaInfo;
    use crate::logica::{Gesto, MonitorInfo, Rect};

    fn no_disponible<T>(que: &str) -> Result<T, String> {
        Err(format!(
            "{que}: no disponible en este entorno (ManoSegura 3.0 solo implementa Linux y Windows; «Sin verificar» en este sistema)."
        ))
    }

    pub fn nombre_sistema() -> &'static str {
        "otro"
    }
    pub fn monitores() -> Result<Vec<MonitorInfo>, String> {
        no_disponible("Listar monitores")
    }
    pub fn ventanas() -> Result<Vec<VentanaInfo>, String> {
        no_disponible("Listar ventanas")
    }
    pub fn enfocar(_ventana: &VentanaInfo) -> Result<(), String> {
        no_disponible("Enfocar una ventana")
    }
    pub fn captura_rect(_rect: Rect) -> Result<image::RgbaImage, String> {
        no_disponible("Capturar la pantalla")
    }
    pub fn mover_mano(_x: i32, _y: i32) -> Result<(), String> {
        no_disponible("Mover la mano de la IA")
    }
    pub fn clic(_x: i32, _y: i32, _boton: &str, _restaurar: bool) -> Result<(), String> {
        no_disponible("Hacer clic")
    }
    pub fn arrastrar(_x1: i32, _y1: i32, _x2: i32, _y2: i32, _restaurar: bool) -> Result<(), String> {
        no_disponible("Arrastrar")
    }
    pub fn rueda(_x: i32, _y: i32, _pasos: i32) -> Result<(), String> {
        no_disponible("Usar la rueda del ratón")
    }
    pub fn teclear(_texto: &str) -> Result<(), String> {
        no_disponible("Escribir texto")
    }
    pub fn tecla(_combo: &str) -> Result<(), String> {
        no_disponible("Pulsar teclas")
    }
    pub fn pegar(_texto: &str) -> Result<(), String> {
        no_disponible("Pegar texto")
    }
    pub fn arbol_texto(_ventana: &VentanaInfo) -> Result<Vec<String>, String> {
        no_disponible("Árbol de elementos")
    }
    pub fn consentimiento(_titulo: &str, _mensaje: &str, _timeout_s: u64) -> bool {
        // Sin diálogo del sistema no hay permiso: nunca `true` por defecto.
        false
    }
    pub fn abrir_aplicacion(_nombre: &str) -> Result<(), String> {
        no_disponible("Abrir una aplicación")
    }
    pub fn activar_admin() -> Result<(), String> {
        no_disponible("Activar administrador")
    }
    pub fn es_admin() -> bool {
        false
    }
    pub fn ejecutar_consola(
        _comando: &str,
        _sudo: bool,
        _timeout_s: u64,
        _carpeta: &str,
    ) -> Result<(i32, String), String> {
        no_disponible("Ejecutar en consola")
    }
    pub fn herramientas_faltantes() -> Vec<String> {
        vec![
            "Sistema no soportado por ManoSegura 3.0 (solo Linux y Windows): «Sin verificar»."
                .to_string(),
        ]
    }
    pub fn overlay_mano(_gesto: Gesto, _x: i32, _y: i32, _visible: bool) {
        // Sin overlay en este sistema: el panel egui dibuja la mano.
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub use otro::*;
