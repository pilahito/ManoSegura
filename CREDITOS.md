# Créditos y licencias / Credits and licenses

ManoSegura 3.0 está escrita **toda en Rust**, sin código copiado de otros
proyectos. Dependencias (crates) utilizadas:

| Crate | Uso | Licencia |
|---|---|---|
| `eframe` / `egui` / `epaint` 0.29 | Interfaz nativa del panel, la mano con ojos y las vistas | MIT OR Apache-2.0 |
| `serde` (derive) | Configuración y estado en JSON | MIT OR Apache-2.0 |
| `serde_json` | Respuestas compactas, lotes de pasos, auditoría | MIT OR Apache-2.0 |
| `image` (png, jpeg) | Capturas eco/mini/zoom y vistas JPG | MIT OR Apache-2.0 |

Herramientas del sistema que ManoSegura puede invocar en Linux (programas
externos, no código reutilizado; se ejecutan con argumentos fijos, sin
shell): `grim`, `hyprctl`, `ydotool`, `xdotool`, `maim`, `zenity`/`kdialog`,
`pkexec` (polkit) y `sudo`. En Windows se usa la API Win32 del sistema
(user32/gdi32/shell32) mediante FFI declarada en el propio código Rust.

La mano con guante, los ojos, los iconos y el diseño del panel son dibujo
vectorial propio en código (`src/mano.rs`, `src/interfaz.rs`), sin imágenes
ni marcas de terceros. Sin telemetría, sin nube, sin cuentas.

ManoSegura se distribuye bajo la ManoSegura Source-Available License v1.0
del repositorio original.
