//! Plataforma Windows de ManoSegura 3.0, todo en Rust.
//!
//! FFI Win32 declarada a mano (`user32`/`gdi32`/`shell32`/`advapi32`/
//! `kernel32`), sin crate `windows` y sin PowerShell. El `unsafe` se
//! concentra en llamadas concretas y comentadas; los punteros que cruzan a
//! los callbacks de enumeración apuntan a `Vec` locales que viven hasta que
//! la enumeración termina.
//!
//! Límites honestos:
//! - «Sin verificar en Windows» hasta probarlo en un PC real.
//! - `arbol_texto` (UI Automation) no está implementado en esta versión
//!   Rust: devuelve error honesto, no un árbol inventado.
//! - `consentimiento` usa `MessageBoxW`, que no tiene timeout propio: el
//!   diálogo espera al usuario (el timeout no se puede imponer sin trucos
//!   no documentados). Sin respuesta no hay permiso, como siempre.
//! - La contraseña solo se escribe en el aviso UAC de Windows
//!   (`ShellExecuteW` con `runas`): aquí nunca se lee ni se pasa.
//! - La consola usa el intérprete del sistema (`cmd /C`) con el comando ya
//!   clasificado por `logica`; es la única vía con salida capturable.

use super::VentanaInfo;
use crate::logica::{Gesto, MonitorInfo, Rect};
use std::ffi::c_void;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ------------------------------------------------------------- tipos FFI
// Alias mínimos de Win32. Los handles son punteros opacos.

type Bool = i32;
type Dword = u32;
type Uint = u32;
type Long = i32;
type Word = u16;
type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type Hmonitor = *mut c_void;
type Handle = *mut c_void;
type Lparam = isize;
#[allow(dead_code)] // por completitud de la FFI, aunque hoy no se usa
type Wparam = usize;

const TRUE: Bool = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: Long,
    y: Long,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RectWin {
    left: Long,
    top: Long,
    right: Long,
    bottom: Long,
}

#[repr(C)]
struct MonitorInfoExW {
    cb_size: Dword,
    rc_monitor: RectWin,
    rc_work: RectWin,
    dw_flags: Dword,
    sz_device: [u16; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BitmapInfoHeader {
    bi_size: Dword,
    bi_width: Long,
    bi_height: Long,
    bi_planes: Word,
    bi_bit_count: Word,
    bi_compression: Dword,
    bi_size_image: Dword,
    bi_x_pels_per_meter: Long,
    bi_y_pels_per_meter: Long,
    bi_clr_used: Dword,
    bi_clr_important: Dword,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: Long,
    dy: Long,
    mouse_data: Dword,
    dw_flags: Dword,
    time: Dword,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeybdInput {
    w_vk: Word,
    w_scan: Word,
    dw_flags: Dword,
    time: Dword,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HardwareInput {
    u_msg: Dword,
    w_param_l: Word,
    w_param_h: Word,
}

#[repr(C)]
#[derive(Clone, Copy)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
    hi: HardwareInput,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Input {
    tipo: Dword,
    u: InputUnion,
}

#[repr(C)]
struct TokenElevation {
    token_is_elevated: Dword,
}

type MonitorEnumProc =
    unsafe extern "system" fn(Hmonitor, Hdc, *mut RectWin, Lparam) -> Bool;
type WndEnumProc = unsafe extern "system" fn(Hwnd, Lparam) -> Bool;

#[link(name = "user32")]
extern "system" {
    fn EnumDisplayMonitors(
        hdc: Hdc,
        clip: *const RectWin,
        proc_: MonitorEnumProc,
        data: Lparam,
    ) -> Bool;
    fn GetMonitorInfoW(monitor: Hmonitor, info: *mut MonitorInfoExW) -> Bool;
    fn EnumWindows(proc_: WndEnumProc, data: Lparam) -> Bool;
    fn IsWindow(hwnd: Hwnd) -> Bool;
    fn IsWindowVisible(hwnd: Hwnd) -> Bool;
    fn IsIconic(hwnd: Hwnd) -> Bool;
    fn ShowWindow(hwnd: Hwnd, cmd_show: i32) -> Bool;
    fn SetForegroundWindow(hwnd: Hwnd) -> Bool;
    fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
    fn GetWindowTextW(hwnd: Hwnd, texto: *mut u16, max: i32) -> i32;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut RectWin) -> Bool;
    fn GetCursorPos(punto: *mut Point) -> Bool;
    fn SetCursorPos(x: i32, y: i32) -> Bool;
    fn SendInput(n: Uint, entradas: *const Input, tamano: i32) -> Uint;
    fn MessageBoxW(hwnd: Hwnd, texto: *const u16, titulo: *const u16, tipo: Uint) -> i32;
    fn GetDC(hwnd: Hwnd) -> Hdc;
    fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
    fn OpenClipboard(hwnd: Hwnd) -> Bool;
    fn EmptyClipboard() -> Bool;
    fn SetClipboardData(formato: Uint, memoria: Handle) -> Handle;
    fn CloseClipboard() -> Bool;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn CreateCompatibleBitmap(hdc: Hdc, ancho: i32, alto: i32) -> Handle;
    fn SelectObject(hdc: Hdc, objeto: Handle) -> Handle;
    fn BitBlt(
        destino: Hdc,
        x: i32,
        y: i32,
        ancho: i32,
        alto: i32,
        origen: Hdc,
        x_origen: i32,
        y_origen: i32,
        operacion: Dword,
    ) -> Bool;
    fn GetDIBits(
        hdc: Hdc,
        bitmap: Handle,
        inicio: Uint,
        lineas: Uint,
        bits: *mut c_void,
        info: *mut BitmapInfo,
        uso: Uint,
    ) -> i32;
    fn DeleteObject(objeto: Handle) -> Bool;
    fn DeleteDC(hdc: Hdc) -> Bool;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> Dword;
    fn GetCurrentProcess() -> Handle;
    fn CloseHandle(objeto: Handle) -> Bool;
    fn GlobalAlloc(flags: Uint, bytes: usize) -> Handle;
    fn GlobalLock(memoria: Handle) -> *mut c_void;
    fn GlobalUnlock(memoria: Handle) -> Bool;
    fn GlobalFree(memoria: Handle) -> Handle;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(proceso: Handle, acceso: Dword, token: *mut Handle) -> Bool;
    fn GetTokenInformation(
        token: Handle,
        clase: i32,
        info: *mut c_void,
        longitud: Dword,
        longitud_devuelta: *mut Dword,
    ) -> Bool;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: Hwnd,
        operacion: *const u16,
        fichero: *const u16,
        parametros: *const u16,
        carpeta: *const u16,
        mostrar: i32,
    ) -> isize;
}

// --------------------------------------------------------------- utilidades

pub fn nombre_sistema() -> &'static str {
    "windows"
}

/// Cadena UTF-16 terminada en 0 para las APIs `*W`.
fn ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Lee una cadena UTF-16 terminada en 0 de un buffer fijo.
fn desde_ancho(buffer: &[u16]) -> String {
    let fin = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..fin])
}

fn ultimo_error() -> Dword {
    // SAFETY: GetLastError no tiene precondiciones.
    unsafe { GetLastError() }
}

fn recortar(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let corte: String = s.chars().take(max).collect();
        format!("{corte}…")
    }
}

fn a_rect(r: RectWin) -> Rect {
    Rect {
        x: r.left,
        y: r.top,
        w: r.right - r.left,
        h: r.bottom - r.top,
    }
}

// --------------------------------------------------------------- monitores

unsafe extern "system" fn recoger_monitor(
    monitor: Hmonitor,
    _hdc: Hdc,
    _rect: *mut RectWin,
    datos: Lparam,
) -> Bool {
    // SAFETY: `datos` es el puntero al Vec local de `monitores()`, vivo
    // durante toda la enumeración. No se hace panic dentro del callback.
    let lista = &mut *(datos as *mut Vec<MonitorInfo>);
    let mut info = MonitorInfoExW {
        cb_size: std::mem::size_of::<MonitorInfoExW>() as Dword,
        rc_monitor: RectWin::default(),
        rc_work: RectWin::default(),
        dw_flags: 0,
        sz_device: [0; 32],
    };
    if GetMonitorInfoW(monitor, &mut info) != 0 {
        let nombre = desde_ancho(&info.sz_device);
        lista.push(MonitorInfo {
            id: nombre.clone(),
            nombre,
            bounds: a_rect(info.rc_monitor),
            // MONITORINFOF_PRIMARY = 1
            primario: info.dw_flags & 1 != 0,
        });
    }
    TRUE
}

pub fn monitores() -> Result<Vec<MonitorInfo>, String> {
    let mut lista: Vec<MonitorInfo> = Vec::new();
    // SAFETY: callback válido; el puntero a `lista` vive hasta que
    // EnumDisplayMonitors vuelve (es síncrono).
    let ok = unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            recoger_monitor,
            &mut lista as *mut Vec<MonitorInfo> as Lparam,
        )
    };
    if ok == 0 || lista.is_empty() {
        return Err(format!(
            "No puedo listar monitores en Windows (EnumDisplayMonitors, error {}). «Sin lectura».",
            ultimo_error()
        ));
    }
    if !lista.iter().any(|m| m.primario) {
        lista[0].primario = true;
    }
    Ok(lista)
}

// ---------------------------------------------------------------- ventanas

unsafe extern "system" fn recoger_ventana(hwnd: Hwnd, datos: Lparam) -> Bool {
    // SAFETY: `datos` es el puntero al Vec local de `ventanas()`, vivo
    // durante toda la enumeración. Sin panics dentro del callback.
    let lista = &mut *(datos as *mut Vec<VentanaInfo>);
    if IsWindowVisible(hwnd) == 0 {
        return TRUE;
    }
    let longitud = GetWindowTextLengthW(hwnd);
    if longitud <= 0 || longitud > 4096 {
        return TRUE;
    }
    let mut buffer = vec![0u16; longitud as usize + 1];
    let escritos = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
    if escritos <= 0 {
        return TRUE;
    }
    let titulo = desde_ancho(&buffer);
    if titulo.trim().is_empty() {
        return TRUE;
    }
    let mut rect = RectWin::default();
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return TRUE;
    }
    let rect = a_rect(rect);
    if rect.w <= 0 || rect.h <= 0 {
        return TRUE;
    }
    lista.push(VentanaInfo {
        id: (hwnd as usize).to_string(),
        titulo,
        rect,
        monitor: None, // se rellena fuera, con la lista de monitores
    });
    TRUE
}

pub fn ventanas() -> Result<Vec<VentanaInfo>, String> {
    let mut lista: Vec<VentanaInfo> = Vec::new();
    // SAFETY: callback válido; el puntero a `lista` vive hasta que
    // EnumWindows vuelve (es síncrono).
    let ok = unsafe {
        EnumWindows(
            recoger_ventana,
            &mut lista as *mut Vec<VentanaInfo> as Lparam,
        )
    };
    if ok == 0 {
        return Err(format!(
            "No puedo listar ventanas en Windows (EnumWindows, error {}). «Sin lectura».",
            ultimo_error()
        ));
    }
    if let Ok(mons) = monitores() {
        for v in &mut lista {
            let (cx, cy) = (v.rect.x + v.rect.w / 2, v.rect.y + v.rect.h / 2);
            v.monitor = mons.iter().position(|m| {
                cx >= m.bounds.x
                    && cx < m.bounds.x + m.bounds.w
                    && cy >= m.bounds.y
                    && cy < m.bounds.y + m.bounds.h
            });
        }
    }
    Ok(lista)
}

fn hwnd_de(ventana: &VentanaInfo) -> Result<Hwnd, String> {
    let valor: usize = ventana
        .id
        .trim()
        .parse()
        .map_err(|_| format!("Identificador de ventana no válido: «{}».", ventana.id))?;
    if valor == 0 {
        return Err("Identificador de ventana vacío.".into());
    }
    Ok(valor as Hwnd)
}

pub fn enfocar(ventana: &VentanaInfo) -> Result<(), String> {
    let hwnd = hwnd_de(ventana)?;
    // SAFETY: hwnd viene de EnumWindows (vía ventanas()); IsWindow comprueba
    // que sigue existiendo antes de tocarlo.
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err(format!(
                "La ventana «{}» ya no existe. Vuelve a listar ventanas.",
                recortar(&ventana.titulo, 80)
            ));
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, 9); // SW_RESTORE
        }
        if SetForegroundWindow(hwnd) == 0 {
            return Err(format!(
                "Windows no permitió traer al frente «{}» (restricción de foco del sistema, \
                 error {}). Haz clic tú en esa ventana y reintenta. «Sin verificar».",
                recortar(&ventana.titulo, 80),
                ultimo_error()
            ));
        }
    }
    Ok(())
}

// ----------------------------------------------------------------- captura

/// Captura esa zona de pantalla con BitBlt (incluye ventanas en capas:
/// CAPTUREBLT). Coordenadas del escritorio virtual, pueden ser negativas.
pub fn captura_rect(rect: Rect) -> Result<image::RgbaImage, String> {
    if rect.w <= 0 || rect.h <= 0 || rect.w > 16384 || rect.h > 16384 {
        return Err(format!(
            "Captura: tamaño no válido {}x{} (debe ser entre 1 y 16384 por lado).",
            rect.w, rect.h
        ));
    }
    // SAFETY: secuencia GDI estándar; cada recurso se libera en todos los
    // caminos (ver limpieza al final) y los buffers son locales.
    unsafe {
        let pantalla = GetDC(std::ptr::null_mut());
        if pantalla.is_null() {
            return Err(format!(
                "Captura: GetDC falló (error {}). «Sin lectura».",
                ultimo_error()
            ));
        }
        let memoria = CreateCompatibleDC(pantalla);
        if memoria.is_null() {
            ReleaseDC(std::ptr::null_mut(), pantalla);
            return Err(format!(
                "Captura: CreateCompatibleDC falló (error {}). «Sin lectura».",
                ultimo_error()
            ));
        }
        let bitmap = CreateCompatibleBitmap(pantalla, rect.w, rect.h);
        if bitmap.is_null() {
            DeleteDC(memoria);
            ReleaseDC(std::ptr::null_mut(), pantalla);
            return Err(format!(
                "Captura: CreateCompatibleBitmap falló (error {}). «Sin lectura».",
                ultimo_error()
            ));
        }
        let anterior = SelectObject(memoria, bitmap);
        // SRCCOPY | CAPTUREBLT
        let copiado = BitBlt(
            memoria,
            0,
            0,
            rect.w,
            rect.h,
            pantalla,
            rect.x,
            rect.y,
            0x00CC_0020 | 0x4000_0000,
        );
        // GetDIBits exige que el bitmap no esté seleccionado en un DC.
        SelectObject(memoria, anterior);

        let resultado = if copiado == 0 {
            Err(format!(
                "Captura: BitBlt falló (error {}). «Sin lectura».",
                ultimo_error()
            ))
        } else {
            let mut info = BitmapInfo {
                bmi_header: BitmapInfoHeader {
                    bi_size: std::mem::size_of::<BitmapInfoHeader>() as Dword,
                    bi_width: rect.w,
                    bi_height: -rect.h, // negativo = filas de arriba abajo
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: 0, // BI_RGB
                    ..Default::default()
                },
                bmi_colors: [0; 1],
            };
            let mut bgra = vec![0u8; (rect.w as usize) * (rect.h as usize) * 4];
            let lineas = GetDIBits(
                memoria,
                bitmap,
                0,
                rect.h as Uint,
                bgra.as_mut_ptr() as *mut c_void,
                &mut info,
                0, // DIB_RGB_COLORS
            );
            if lineas == 0 {
                Err(format!(
                    "Captura: GetDIBits falló (error {}). «Sin lectura».",
                    ultimo_error()
                ))
            } else {
                // BGRA -> RGBA. BitBlt suele dejar el alfa a 0: si todo el
                // alfa es 0, la imagen es opaca.
                let alfa_todo_cero = bgra.iter().skip(3).step_by(4).all(|a| *a == 0);
                let mut rgba = Vec::with_capacity(bgra.len());
                for pixel in bgra.chunks_exact(4) {
                    rgba.push(pixel[2]);
                    rgba.push(pixel[1]);
                    rgba.push(pixel[0]);
                    rgba.push(if alfa_todo_cero { 255 } else { pixel[3] });
                }
                image::RgbaImage::from_raw(rect.w as u32, rect.h as u32, rgba).ok_or_else(|| {
                    "Captura: la imagen capturada no tiene el tamaño esperado (Sin lectura)."
                        .to_string()
                })
            }
        };
        DeleteObject(bitmap);
        DeleteDC(memoria);
        ReleaseDC(std::ptr::null_mut(), pantalla);
        resultado
    }
}

// ------------------------------------------------- mano de la IA (lógica)

/// Posición lógica de la mano guante con ojos.
static MANO: Mutex<(i32, i32, bool)> = Mutex::new((0, 0, false));

/// Solo actualiza la posición lógica de la mano de la IA.
/// NO mueve el ratón real del usuario.
pub fn mover_mano(x: i32, y: i32) -> Result<(), String> {
    if let Ok(mut mano) = MANO.lock() {
        *mano = (x, y, true);
    }
    Ok(())
}

/// No-op visual documentado en Windows: no se crea una ventana layered
/// click-through propia en esta versión; el panel egui dibuja la mano
/// guante con ojos y el estado guarda gesto y posición. Aquí solo se anota
/// la posición lógica pedida.
pub fn overlay_mano(_gesto: Gesto, x: i32, y: i32, visible: bool) {
    if let Ok(mut mano) = MANO.lock() {
        *mano = (x, y, visible);
    }
}

// ------------------------------------------------------- ratón y teclado

const INPUT_MOUSE: Dword = 0;
const INPUT_KEYBOARD: Dword = 1;
const MOUSEEVENTF_LEFTDOWN: Dword = 0x0002;
const MOUSEEVENTF_LEFTUP: Dword = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: Dword = 0x0008;
const MOUSEEVENTF_RIGHTUP: Dword = 0x0010;
const MOUSEEVENTF_MIDDLEDOWN: Dword = 0x0020;
const MOUSEEVENTF_MIDDLEUP: Dword = 0x0040;
const MOUSEEVENTF_WHEEL: Dword = 0x0800;
const KEYEVENTF_KEYUP: Dword = 0x0002;
const KEYEVENTF_UNICODE: Dword = 0x0004;

fn entrada_raton(flags: Dword, datos: Dword) -> Input {
    Input {
        tipo: INPUT_MOUSE,
        u: InputUnion {
            mi: MouseInput {
                dx: 0,
                dy: 0,
                mouse_data: datos,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

fn entrada_tecla_vk(vk: Word, soltar: bool) -> Input {
    Input {
        tipo: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: vk,
                w_scan: 0,
                dw_flags: if soltar { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

fn enviar(entradas: &[Input], que: &str) -> Result<(), String> {
    if entradas.is_empty() {
        return Ok(());
    }
    // SAFETY: el slice es válido durante la llamada; el tamaño de Input es
    // el que espera SendInput en esta arquitectura.
    let enviadas = unsafe {
        SendInput(
            entradas.len() as Uint,
            entradas.as_ptr(),
            std::mem::size_of::<Input>() as i32,
        )
    };
    if enviadas as usize != entradas.len() {
        return Err(format!(
            "{que}: SendInput solo envió {enviadas} de {} eventos (error {}). \
             Puede ser la protección UIPI si la ventana destino corre como administrador \
             y ManoSegura no. «Sin verificar».",
            entradas.len(),
            ultimo_error()
        ));
    }
    Ok(())
}

fn cursor_real() -> Option<(i32, i32)> {
    let mut punto = Point::default();
    // SAFETY: puntero a una variable local válida.
    if unsafe { GetCursorPos(&mut punto) } != 0 {
        Some((punto.x, punto.y))
    } else {
        None
    }
}

fn poner_cursor(x: i32, y: i32) -> Result<(), String> {
    // SAFETY: sin punteros; coordenadas del escritorio virtual.
    if unsafe { SetCursorPos(x, y) } == 0 {
        return Err(format!(
            "No pude mover el cursor del sistema a ({x},{y}) (error {}).",
            ultimo_error()
        ));
    }
    Ok(())
}

fn con_restauracion(
    resultado: Result<(), String>,
    antes: Option<(i32, i32)>,
    restaurar: bool,
) -> Result<(), String> {
    let restauracion = if restaurar {
        match antes {
            Some((x, y)) => poner_cursor(x, y),
            None => Ok(()),
        }
    } else {
        Ok(())
    };
    match (resultado, restauracion) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(e)) => Err(format!(
            "La acción se hizo, pero no pude devolver tu ratón a su sitio: {e}"
        )),
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(e2)) => Err(format!("{e} Además, no pude restaurar tu ratón: {e2}")),
    }
}

pub fn clic(x: i32, y: i32, boton: &str, restaurar: bool) -> Result<(), String> {
    let boton = boton.to_lowercase();
    let (abajo, arriba) = match boton.as_str() {
        "left" | "double" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => {
            return Err(format!(
                "Clic: botón no válido «{boton}» (usa left, right, double o middle)."
            ))
        }
    };
    let antes = if restaurar { cursor_real() } else { None };
    let accion = (|| -> Result<(), String> {
        poner_cursor(x, y)?;
        std::thread::sleep(Duration::from_millis(30));
        enviar(
            &[entrada_raton(abajo, 0), entrada_raton(arriba, 0)],
            "Hacer clic",
        )?;
        if boton == "double" {
            std::thread::sleep(Duration::from_millis(80));
            enviar(
                &[entrada_raton(abajo, 0), entrada_raton(arriba, 0)],
                "Hacer doble clic",
            )?;
        }
        Ok(())
    })();
    con_restauracion(accion, antes, restaurar)
}

pub fn arrastrar(x1: i32, y1: i32, x2: i32, y2: i32, restaurar: bool) -> Result<(), String> {
    let antes = if restaurar { cursor_real() } else { None };
    let accion = (|| -> Result<(), String> {
        poner_cursor(x1, y1)?;
        std::thread::sleep(Duration::from_millis(60));
        enviar(&[entrada_raton(MOUSEEVENTF_LEFTDOWN, 0)], "Pulsar para arrastrar")?;
        // Aunque un paso intermedio falle, se intenta soltar siempre.
        let mut resultado: Result<(), String> = Ok(());
        for k in 1..=10 {
            let ix = x1 + ((x2 - x1) as i64 * k as i64 / 10) as i32;
            let iy = y1 + ((y2 - y1) as i64 * k as i64 / 10) as i32;
            if let Err(e) = poner_cursor(ix, iy) {
                resultado = Err(e);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let soltar = enviar(&[entrada_raton(MOUSEEVENTF_LEFTUP, 0)], "Soltar tras arrastrar");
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
/// (En Win32, rueda positiva = hacia arriba; por eso el signo se invierte.)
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
        poner_cursor(x, y)?;
        // WHEEL_DELTA = 120 por paso.
        let datos = (-pasos * 120) as Dword;
        enviar(&[entrada_raton(MOUSEEVENTF_WHEEL, datos)], "Usar la rueda")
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
    // Unicode con KEYEVENTF_UNICODE (independiente de la distribución de
    // teclado); salto de línea y tabulador como teclas reales.
    let mut entradas: Vec<Input> = Vec::new();
    let mut chars = texto.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                entradas.push(entrada_tecla_vk(0x0D, false)); // VK_RETURN
                entradas.push(entrada_tecla_vk(0x0D, true));
            }
            '\n' => {
                entradas.push(entrada_tecla_vk(0x0D, false));
                entradas.push(entrada_tecla_vk(0x0D, true));
            }
            '\t' => {
                entradas.push(entrada_tecla_vk(0x09, false)); // VK_TAB
                entradas.push(entrada_tecla_vk(0x09, true));
            }
            _ => {
                let mut unidades = [0u16; 2];
                for unidad in c.encode_utf16(&mut unidades) {
                    for soltar in [false, true] {
                        entradas.push(Input {
                            tipo: INPUT_KEYBOARD,
                            u: InputUnion {
                                ki: KeybdInput {
                                    w_vk: 0,
                                    w_scan: *unidad,
                                    dw_flags: KEYEVENTF_UNICODE
                                        | if soltar { KEYEVENTF_KEYUP } else { 0 },
                                    time: 0,
                                    dw_extra_info: 0,
                                },
                            },
                        });
                    }
                }
            }
        }
    }
    // En tandas, para no construir una sola llamada gigante.
    for tanda in entradas.chunks(512) {
        enviar(tanda, "Escribir texto")?;
    }
    Ok(())
}

/// Código de tecla virtual (VK) de una tecla simple.
fn codigo_vk(tecla: &str) -> Option<Word> {
    if tecla.len() == 1 {
        let c = tecla.chars().next()?;
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as Word);
        }
    }
    Some(match tecla {
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "pageup" | "prior" => 0x21,
        "pagedown" | "next" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "insert" => 0x2D,
        "delete" | "del" => 0x2E,
        "semicolon" | ";" => 0xBA,
        "equal" | "=" => 0xBB,
        "comma" | "," => 0xBC,
        "minus" | "-" => 0xBD,
        "period" | "." => 0xBE,
        "slash" | "/" => 0xBF,
        "grave" | "`" => 0xC0,
        "leftbracket" | "[" => 0xDB,
        "backslash" | "\\" => 0xDC,
        "rightbracket" | "]" => 0xDD,
        "apostrophe" | "quote" | "'" => 0xDE,
        f if f.starts_with('f') => {
            let n: u32 = f[1..].parse().ok()?;
            if (1..=12).contains(&n) {
                0x70 + (n as Word) - 1 // VK_F1 = 0x70
            } else {
                return None;
            }
        }
        _ => return None,
    })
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
        return Err("Tecla: la tecla Windows/Super no está permitida.".into());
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
    let mut vks_mod: Vec<Word> = Vec::new();
    for m in modificadores {
        vks_mod.push(match *m {
            "ctrl" | "control" => 0x11, // VK_CONTROL
            "alt" => 0x12,              // VK_MENU
            "shift" => 0x10,            // VK_SHIFT
            _ => {
                return Err(format!(
                    "Tecla: modificador no válido «{m}» (usa ctrl, alt o shift)."
                ))
            }
        });
    }
    let vk = codigo_vk(tecla_final).ok_or_else(|| {
        format!(
            "Tecla: «{tecla_final}» no reconocida (usa enter, esc, tab, flechas, F1-F12 o una letra)."
        )
    })?;
    let mut entradas: Vec<Input> = Vec::new();
    for m in &vks_mod {
        entradas.push(entrada_tecla_vk(*m, false));
    }
    entradas.push(entrada_tecla_vk(vk, false));
    entradas.push(entrada_tecla_vk(vk, true));
    for m in vks_mod.iter().rev() {
        entradas.push(entrada_tecla_vk(*m, true));
    }
    if let Err(e) = enviar(&entradas, "Pulsar teclas") {
        // Intentar soltar los modificadores para no dejarlos pulsados.
        let soltar: Vec<Input> = vks_mod
            .iter()
            .rev()
            .map(|m| entrada_tecla_vk(*m, true))
            .collect();
        let _ = enviar(&soltar, "Soltar modificadores");
        return Err(e);
    }
    Ok(())
}

/// Pegar: portapapeles de Windows (CF_UNICODETEXT) y luego Ctrl+V. Si el
/// portapapeles no se puede abrir, se escribe el texto con `teclear`
/// (documentado: mismo resultado visible, sin pasar por el portapapeles).
pub fn pegar(texto: &str) -> Result<(), String> {
    if texto.is_empty() {
        return Ok(());
    }
    validar_texto(texto, "Pegar")?;
    if poner_en_portapapeles(texto).is_err() {
        return teclear(texto);
    }
    tecla("ctrl+v").map_err(|e| {
        format!("El texto quedó en el portapapeles, pero no pude pulsar Ctrl+V: {e}")
    })
}

fn poner_en_portapapeles(texto: &str) -> Result<(), String> {
    let unidades = ancho(texto);
    // SAFETY: secuencia estándar del portapapeles; la memoria global pasa a
    // ser del sistema si SetClipboardData acierta (no se libera entonces) y
    // se libera aquí si falla. El portapapeles se cierra siempre.
    unsafe {
        let mut abierto = false;
        for _ in 0..10 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                abierto = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if !abierto {
            return Err(format!(
                "Portapapeles ocupado por otra aplicación (error {}).",
                ultimo_error()
            ));
        }
        let resultado = (|| -> Result<(), String> {
            if EmptyClipboard() == 0 {
                return Err(format!("EmptyClipboard falló (error {}).", ultimo_error()));
            }
            // GMEM_MOVEABLE = 0x0002
            let memoria = GlobalAlloc(0x0002, unidades.len() * 2);
            if memoria.is_null() {
                return Err(format!("GlobalAlloc falló (error {}).", ultimo_error()));
            }
            let destino = GlobalLock(memoria) as *mut u16;
            if destino.is_null() {
                GlobalFree(memoria);
                return Err(format!("GlobalLock falló (error {}).", ultimo_error()));
            }
            std::ptr::copy_nonoverlapping(unidades.as_ptr(), destino, unidades.len());
            GlobalUnlock(memoria);
            // CF_UNICODETEXT = 13
            if SetClipboardData(13, memoria).is_null() {
                let error = ultimo_error();
                GlobalFree(memoria);
                return Err(format!("SetClipboardData falló (error {error})."));
            }
            Ok(())
        })();
        CloseClipboard();
        resultado
    }
}

pub fn arbol_texto(ventana: &VentanaInfo) -> Result<Vec<String>, String> {
    Err(format!(
        "Árbol de elementos de «{}»: UI Automation no está implementado en esta \
         versión Rust. «Sin verificar/no disponible»: usa captura eco + clic por coordenadas.",
        recortar(&ventana.titulo, 80)
    ))
}

// --------------------------------------------------------- consentimiento

/// Diálogo del sistema (`MessageBoxW`, Sí/No). Límite honesto:
/// `MessageBoxW` no tiene timeout propio, así que `timeout_s` no se puede
/// imponer sin APIs no documentadas; el diálogo espera a que el usuario
/// responda. Cerrar el diálogo o pulsar «No» = `false`, nunca permiso por
/// defecto.
pub fn consentimiento(titulo: &str, mensaje: &str, _timeout_s: u64) -> bool {
    let titulo_w = ancho(&recortar(titulo, 120));
    let mensaje_w = ancho(&recortar(mensaje, 2000));
    // MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND
    let tipo: Uint = 0x0000_0004 | 0x0000_0020 | 0x0004_0000 | 0x0001_0000;
    // SAFETY: cadenas UTF-16 terminadas en 0, válidas durante la llamada.
    let respuesta = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            mensaje_w.as_ptr(),
            titulo_w.as_ptr(),
            tipo,
        )
    };
    respuesta == 6 // IDYES
}

// ------------------------------------------------------------ aplicaciones

/// Nombre simple de aplicación: sin separadores de ruta, sin espacios, sin
/// metacaracteres. Ejemplos válidos: `notepad`, `code`, `firefox.exe`.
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
             espacios ni símbolos (ejemplos: notepad, code, firefox). Recibido: «{nombre}»."
        ));
    }
    Ok(nombre.to_string())
}

pub fn abrir_aplicacion(nombre: &str) -> Result<(), String> {
    let nombre = validar_nombre_app(nombre)?;
    let operacion = ancho("open");
    let fichero = ancho(&nombre);
    // SAFETY: cadenas UTF-16 terminadas en 0; parámetros y carpeta nulos.
    // SW_SHOWNORMAL = 1. ShellExecuteW devuelve > 32 si acierta.
    let resultado = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operacion.as_ptr(),
            fichero.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if resultado > 32 {
        Ok(())
    } else {
        Err(format!(
            "Abrir aplicación: Windows no pudo abrir «{nombre}» (ShellExecuteW código {resultado}, \
             error {}). Revisa el nombre del ejecutable.",
            ultimo_error()
        ))
    }
}

// ------------------------------------------------------------ administrador

/// ¿El proceso corre ya elevado (token con elevación UAC)?
pub fn es_admin() -> bool {
    // SAFETY: token del proceso actual; se cierra siempre. TOKEN_QUERY =
    // 0x0008; clase TokenElevation = 20.
    unsafe {
        let mut token: Handle = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), 0x0008, &mut token) == 0 {
            return false;
        }
        let mut elevacion = TokenElevation {
            token_is_elevated: 0,
        };
        let mut devuelto: Dword = 0;
        let ok = GetTokenInformation(
            token,
            20,
            &mut elevacion as *mut TokenElevation as *mut c_void,
            std::mem::size_of::<TokenElevation>() as Dword,
            &mut devuelto,
        );
        CloseHandle(token);
        ok != 0 && elevacion.token_is_elevated != 0
    }
}

/// Relanza el ejecutable actual elevado vía `ShellExecuteW` con `runas`:
/// sale el aviso UAC de Windows y el usuario acepta (y escribe su
/// contraseña solo si Windows la pide, en su aviso). La copia elevada
/// arranca sin argumentos (panel/modo por defecto); este proceso sigue sin
/// elevar, así que quien llama debe dejar paso a la copia elevada.
pub fn activar_admin() -> Result<(), String> {
    if es_admin() {
        return Ok(());
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Administrador: no se pudo saber el ejecutable actual: {e}"))?;
    let operacion = ancho("runas");
    let fichero = ancho(&exe.to_string_lossy());
    // SAFETY: cadenas UTF-16 terminadas en 0; sin parámetros ni carpeta.
    let resultado = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operacion.as_ptr(),
            fichero.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    };
    if resultado > 32 {
        return Ok(());
    }
    let error = ultimo_error();
    if error == 1223 {
        // ERROR_CANCELLED: el usuario rechazó el aviso UAC.
        return Err(
            "Administrador NO activado: rechazaste el aviso UAC de Windows. Sigues en modo normal."
                .into(),
        );
    }
    Err(format!(
        "Administrador NO activado: ShellExecuteW (runas) falló (código {resultado}, error {error}). \
         Sigues en modo normal."
    ))
}

// ---------------------------------------------------------------- consola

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

/// Ejecuta un comando ya clasificado por `logica` con el intérprete del
/// sistema (`cmd /C`, imprescindible en Windows para capturar la salida de
/// comandos y herramientas .cmd/.bat). Timeout real: al vencer se mata
/// `cmd` (los procesos hijos que el comando haya lanzado pueden sobrevivir;
/// límite honesto). Devuelve (código, salida recortada a 8000 caracteres).
///
/// Con `sudo = true` exige que este proceso ya corra elevado (modo
/// administrador activado por el dueño con UAC): elevar comando a comando
/// perdería la captura de salida, así que sin elevación se devuelve error
/// honesto en vez de fingirlo.
pub fn ejecutar_consola(
    comando: &str,
    sudo: bool,
    timeout_s: u64,
    carpeta: &str,
) -> Result<(i32, String), String> {
    let comando = comando.trim();
    if comando.is_empty() {
        return Err("Consola: comando vacío.".into());
    }
    if sudo && !es_admin() {
        return Err(
            "Consola con privilegio en Windows: este proceso no corre elevado. \
             Activa antes el modo ADMINISTRADOR (sale el aviso UAC y lo aceptas tú); \
             no se eleva comando a comando porque se perdería la salida capturada."
                .into(),
        );
    }
    let carpeta = carpeta.trim();
    let dir = if carpeta.is_empty() {
        std::env::current_dir()
            .map_err(|e| format!("Consola: no se pudo saber la carpeta actual: {e}"))?
    } else {
        std::path::PathBuf::from(carpeta)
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

    let mut child = Command::new("cmd.exe")
        .args(["/C", comando])
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Consola: no se pudo ejecutar cmd.exe: {e}"))?;

    // Lectores en hilos para no bloquearnos si cmd llena un pipe.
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

    let limite = Instant::now() + Duration::from_secs(timeout);
    let (codigo, vencido) = loop {
        match child.try_wait() {
            Ok(Some(estado)) => break (estado.code(), false),
            Ok(None) => {
                if Instant::now() >= limite {
                    let _ = child.kill();
                    let estado = child.wait().ok();
                    break (estado.and_then(|e| e.code()), true);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("Consola: error esperando a cmd.exe: {e}")),
        }
    };
    let stdout = rx_out.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    let stderr = rx_err.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    // La consola de Windows suele venir en la página de códigos OEM; se
    // decodifica como UTF-8 con pérdidas (honesto: algún acento puede
    // salir mal si el comando no emite UTF-8).
    let mut texto = String::from_utf8_lossy(&stdout).into_owned();
    let errores = String::from_utf8_lossy(&stderr).into_owned();
    if !errores.trim().is_empty() {
        if !texto.is_empty() && !texto.ends_with('\n') {
            texto.push('\n');
        }
        texto.push_str("[stderr]\n");
        texto.push_str(&errores);
    }
    if vencido {
        return Err(format!(
            "Consola: el comando superó {timeout} s y cmd fue detenido: {comando}{}",
            if texto.trim().is_empty() {
                String::new()
            } else {
                format!("\nSalida parcial:\n{}", recortar(texto.trim(), 2000))
            }
        ));
    }
    Ok((codigo.unwrap_or(-1), truncar_salida(texto)))
}

// ------------------------------------------------------- herramientas

/// En Windows no hacen falta herramientas externas: todo va por Win32.
pub fn herramientas_faltantes() -> Vec<String> {
    Vec::new()
}
