//! ManoSegura 3.0 — configuración, estado persistente y auditoría.
//!
//! - [`Config`]: el `config.json` del dueño, con los mismos campos PascalCase
//!   que el `config.example.json` de la 2.4. Lo que falte se rellena con los
//!   valores por defecto de ese ejemplo; si el fichero no se puede leer o
//!   parsear, se usa la configuración por defecto entera (nunca se cae).
//! - [`Estado`]: lo que el panel y el servidor comparten en disco
//!   (`estado.json` dentro del directorio de estado): pausa/pánico, sesión
//!   con caducidad, modos total/administrador con caducidad, monitor y
//!   ventana confinados, mano guante con ojos y contadores de ahorro eco.
//! - Auditoría: una línea JSON por acción en `logs/auditoria.jsonl`.
//!
//! La contraseña de administrador nunca pasa por aquí: la escribe el dueño
//! en el aviso del sistema (UAC en Windows, pkexec/sudo en Linux).

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::idiomas::Idioma;
use crate::logica::{modo_activo, Nivel, Rect};

// ---------------------------------------------------------------------------
// Configuración (config.json, campos PascalCase como en la 2.4)
// ---------------------------------------------------------------------------

/// Configuración de ManoSegura. En JSON usa los nombres PascalCase de la 2.4
/// (`AdminMinutos`, `CapturaAnchoEco`, ..., `OjosIA`); en Rust, snake_case.
/// Los campos que falten en el JSON toman el valor de [`Config::default`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Config {
    /// Minutos que dura el modo administrador al activarlo el dueño.
    pub admin_minutos: u32,
    /// Ancho máximo de la captura eco (la que ve la IA gastando pocos tokens).
    pub captura_ancho_eco: u32,
    /// Ancho máximo de la captura mini.
    pub captura_ancho_mini: u32,
    /// Calidad JPEG de las capturas (0-100).
    pub captura_calidad_jpeg: u32,
    /// Si la captura no cambió (mismo hash), responder "sin cambios".
    pub captura_sin_cambios: bool,
    /// Segundos que espera la confirmación del dueño antes de rendirse.
    pub confirm_timeout_sec: u32,
    /// Carpeta de trabajo de la consola ("" = la de estado).
    pub consola_carpeta: String,
    /// Lista blanca de consola; vacía = la de defecto de `logica`.
    pub consola_permitidos: Vec<String>,
    /// Lista blanca extra con administrador/total; vacía = la de defecto.
    pub consola_permitidos_admin: Vec<String>,
    /// Segundos máximos de un comando de consola.
    pub consola_timeout_sec: u32,
    /// Trozos de título de ventana prohibidos extra (además de las reglas duras).
    pub extra_blocked_titles: Vec<String>,
    /// Idioma del panel: "es-ES" (predeterminado), "en", "zh-CN" o "ja".
    /// `None` si la config no lo trae (config antigua): entonces manda la
    /// migración de `idioma_en` y, si tampoco está, español. Por eso el
    /// defecto es `None` y no "es-ES": un defecto con valor taparía el
    /// `idioma_en: true` de una config anterior.
    #[serde(default, alias = "idioma", skip_serializing_if = "Option::is_none")]
    pub idioma: Option<String>,
    /// Campo antiguo (bool) de configs previas a los 4 idiomas:
    /// `true` = inglés, `false` = español. Solo se lee como migración;
    /// al guardar se escribe `Idioma` y este campo desaparece.
    #[serde(default, alias = "idioma_en", skip_serializing)]
    pub idioma_en: Option<bool>,
    /// Mostrar el indicador de "CONTROL ACTIVO" en pantalla.
    pub indicador_visible: bool,
    /// Mostrar la mano guante de la IA.
    pub mano_guante: bool,
    /// Opacidad de la mano (0.0-1.0).
    pub mano_opacidad: f64,
    /// Tamaño de la mano en píxeles.
    pub mano_tamano: u32,
    /// Nivel máximo permitido: "ver", "control" o "consola".
    pub nivel_maximo: String,
    /// Zonas de la captura que se tapan siempre (privacidad).
    pub ocultar_zonas: Vec<Rect>,
    /// Los ojos sobre la mano guante miran al punto de acción.
    #[serde(rename = "OjosIA")]
    pub ojos_ia: bool,
    /// Exigir token para hablar con ManoSegura.
    pub requerir_token: bool,
    /// Devolver el ratón real del dueño a su sitio tras un clic.
    pub restaurar_raton: bool,
    /// Minutos que dura una sesión de confianza concedida por el dueño.
    pub sesion_minutos: u32,
    /// Carpeta de capturas ("" = la de estado).
    pub shots_dir: String,
    /// Solo lectura: nada por encima del nivel "ver".
    pub solo_lectura: bool,
    /// Monitor confinado: "primary", un número o un nombre.
    pub target_monitor: String,
    /// Minutos que dura el modo control total al activarlo el dueño.
    pub total_minutos: u32,
    /// Tope de minutos de confianza que se puede conceder de una vez.
    pub trust_max_minutes: u32,
}

impl Default for Config {
    /// Los valores del `config.example.json` de la 2.4.
    fn default() -> Config {
        Config {
            admin_minutos: 15,
            captura_ancho_eco: 960,
            captura_ancho_mini: 480,
            captura_calidad_jpeg: 65,
            captura_sin_cambios: true,
            confirm_timeout_sec: 20,
            consola_carpeta: String::new(),
            consola_permitidos: Vec::new(),
            consola_permitidos_admin: Vec::new(),
            consola_timeout_sec: 60,
            extra_blocked_titles: Vec::new(),
            idioma: None,
            idioma_en: None,
            indicador_visible: true,
            mano_guante: true,
            mano_opacidad: 0.92,
            mano_tamano: 72,
            nivel_maximo: "consola".to_string(),
            ocultar_zonas: Vec::new(),
            ojos_ia: true,
            requerir_token: false,
            restaurar_raton: true,
            sesion_minutos: 30,
            shots_dir: String::new(),
            solo_lectura: false,
            target_monitor: "primary".to_string(),
            total_minutos: 30,
            trust_max_minutes: 60,
        }
    }
}

impl Config {
    /// Carga la config desde `ruta` (JSON). Si el fichero no existe, no se
    /// puede leer o no parsea, devuelve [`Config::default`] sin fallar:
    /// ManoSegura debe arrancar siempre, y con los valores seguros.
    pub fn cargar(ruta: impl AsRef<Path>) -> Config {
        let texto = match fs::read_to_string(ruta.as_ref()) {
            Ok(t) => t,
            Err(_) => return Config::default(),
        };
        serde_json::from_str(&texto).unwrap_or_default()
    }

    /// Nivel máximo como [`Nivel`]. Si el texto de la config no es un nivel
    /// válido, se cae a `Ver` (lo más restrictivo), nunca a lo más permisivo.
    pub fn nivel_maximo(&self) -> Nivel {
        Nivel::desde(&self.nivel_maximo).unwrap_or(Nivel::Ver)
    }

    /// Idioma del panel según la config: manda el campo nuevo `Idioma`;
    /// si falta o no se reconoce, se respeta el antiguo `idioma_en`
    /// (migración); si tampoco está, español de España.
    pub fn idioma(&self) -> Idioma {
        self.idioma
            .as_deref()
            .and_then(Idioma::desde_codigo)
            .or_else(|| self.idioma_en.map(Idioma::desde_idioma_en))
            .unwrap_or_default()
    }

    /// Fija el idioma en el campo nuevo y retira el antiguo, para que al
    /// guardar la config quede ya migrada.
    pub fn fijar_idioma(&mut self, idioma: Idioma) {
        self.idioma = Some(idioma.codigo().to_string());
        self.idioma_en = None;
    }

    /// Guarda la config en `ruta` (JSON bonito, crea el directorio si
    /// falta), con la misma escritura a temporal + renombrado que el
    /// estado. Lo usa el selector de idioma del panel: cambiar de idioma
    /// se aplica al instante y queda guardado sin tocar el resto de
    /// campos del dueño.
    pub fn guardar(&self, ruta: impl AsRef<Path>) -> io::Result<()> {
        let ruta = ruta.as_ref();
        if let Some(padre) = ruta.parent() {
            if !padre.as_os_str().is_empty() {
                fs::create_dir_all(padre)?;
            }
        }
        let texto = serde_json::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let temporal = ruta.with_extension("json.tmp");
        fs::write(&temporal, &texto)?;
        if fs::rename(&temporal, ruta).is_err() {
            let _ = fs::remove_file(&temporal);
            fs::write(ruta, &texto)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Estado persistente (estado.json)
// ---------------------------------------------------------------------------

/// Estado compartido entre el panel del dueño y el servidor de la IA.
/// Se guarda en `estado.json` dentro del directorio de estado; los campos
/// que falten al cargar toman su valor por defecto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Estado {
    /// Pausa puesta por el dueño: no se actúa hasta que la quite.
    pub pausada: bool,
    /// Desactivada (pánico o apagado por el dueño): no se actúa.
    pub desactivada: bool,
    /// Nivel concedido en la sesión de confianza vigente, si hay sesión.
    pub nivel_sesion: Option<Nivel>,
    /// Caducidad de la sesión (segundos Unix; 0 = sin sesión).
    pub sesion_hasta: f64,
    /// Caducidad del modo control total (segundos Unix; 0 = apagado).
    pub total_hasta: f64,
    /// Caducidad del modo administrador (segundos Unix; 0 = apagado).
    pub admin_hasta: f64,
    /// Índice del monitor confinado, si ya se resolvió.
    pub monitor: Option<usize>,
    /// Título de la ventana confinada ("" si ninguna).
    pub ventana_titulo: String,
    /// Rectángulo de la ventana confinada, si se conoce.
    pub ventana_rect: Option<Rect>,
    /// La mano guante está visible/activa.
    pub mano_activa: bool,
    /// Los ojos de la mano están activos.
    pub ojos_activos: bool,
    /// Gesto actual de la mano (nombre de `logica::Gesto`, p. ej. "mirar").
    pub gesto: String,
    /// Posición de la mano (punto de acción) en píxeles de pantalla.
    pub mano_x: i32,
    pub mano_y: i32,
    /// Qué está mirando la IA ahora mismo (texto para el panel).
    pub mirando: String,
    /// Última acción realizada (texto para el panel).
    pub ultima_accion: String,
    /// Bytes ahorrados en total con capturas eco/sin cambios.
    pub ahorro_bytes_total: u64,
    /// Capturas hechas en total.
    pub capturas: u64,
    /// Hash SHA-256 de la última captura (para detectar "sin cambios").
    pub ultimo_hash: String,
}

impl Default for Estado {
    fn default() -> Estado {
        Estado {
            pausada: false,
            desactivada: false,
            nivel_sesion: None,
            sesion_hasta: 0.0,
            total_hasta: 0.0,
            admin_hasta: 0.0,
            monitor: None,
            ventana_titulo: String::new(),
            ventana_rect: None,
            mano_activa: false,
            ojos_activos: true,
            gesto: "oculta".to_string(),
            mano_x: 0,
            mano_y: 0,
            mirando: String::new(),
            ultima_accion: String::new(),
            ahorro_bytes_total: 0,
            capturas: 0,
            ultimo_hash: String::new(),
        }
    }
}

/// Nombre del fichero de estado dentro del directorio de estado.
pub const FICHERO_ESTADO: &str = "estado.json";

impl Estado {
    /// Carga el estado de `dir/estado.json`. Si no existe o no parsea,
    /// devuelve el estado por defecto (arranque limpio, sin modos activos).
    pub fn cargar(dir: &Path) -> Estado {
        let texto = match fs::read_to_string(dir.join(FICHERO_ESTADO)) {
            Ok(t) => t,
            Err(_) => return Estado::default(),
        };
        serde_json::from_str(&texto).unwrap_or_default()
    }

    /// Guarda el estado en `dir/estado.json` (crea el directorio si falta).
    /// Escribe primero a un temporal y renombra, para que un corte a mitad
    /// no deje un `estado.json` corrupto; si el renombrado falla, escribe
    /// directamente.
    pub fn guardar(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let texto = serde_json::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let destino = dir.join(FICHERO_ESTADO);
        let temporal = dir.join("estado.json.tmp");
        fs::write(&temporal, &texto)?;
        if fs::rename(&temporal, &destino).is_err() {
            let _ = fs::remove_file(&temporal);
            fs::write(&destino, &texto)?;
        }
        Ok(())
    }

    /// ¿El modo control total sigue vigente en `ahora` (segundos Unix)?
    /// Solo mira la caducidad: la pausa/desactivación se comprueban aparte
    /// (y el pánico ya pone la caducidad a 0).
    pub fn total_activo(&self, ahora: f64) -> bool {
        modo_activo(self.total_hasta, ahora)
    }

    /// ¿El modo administrador sigue vigente en `ahora` (segundos Unix)?
    pub fn admin_activo(&self, ahora: f64) -> bool {
        modo_activo(self.admin_hasta, ahora)
    }

    /// ¿La sesión de confianza cubre `nivel` en `ahora`? Exige sesión
    /// concedida de nivel suficiente, sin caducar, y ni pausa ni desactivada.
    pub fn sesion_valida(&self, nivel: Nivel, ahora: f64) -> bool {
        if self.pausada || self.desactivada {
            return false;
        }
        match self.nivel_sesion {
            Some(concedido) => nivel <= concedido && modo_activo(self.sesion_hasta, ahora),
            None => false,
        }
    }

    /// Pánico (Ctrl+Alt+P): desactiva ManoSegura, apaga control total y
    /// administrador, cancela la sesión y esconde la mano. El dueño tendrá
    /// que volver a activarla a mano; nada se reactiva solo.
    pub fn panico(&mut self) {
        self.desactivada = true;
        self.pausada = true;
        self.nivel_sesion = None;
        self.sesion_hasta = 0.0;
        self.total_hasta = 0.0;
        self.admin_hasta = 0.0;
        self.mano_activa = false;
        self.gesto = "oculta".to_string();
        self.ultima_accion = "panico".to_string();
    }

    /// Situación general para el panel: "desactivada", "pausa" o "activa"
    /// (claves de `logica::estado_visual`). `ahora` se acepta por simetría
    /// con el resto de comprobaciones temporales; la situación no caduca.
    pub fn situacion(&self, _ahora: f64) -> &'static str {
        if self.desactivada {
            "desactivada"
        } else if self.pausada {
            "pausa"
        } else {
            "activa"
        }
    }
}

// ---------------------------------------------------------------------------
// Tiempo, auditoría y directorio de estado
// ---------------------------------------------------------------------------

/// Ahora en segundos Unix (con fracción). 0.0 si el reloj del sistema
/// estuviera antes de 1970, para que ningún modo parezca vigente.
pub fn ahora_unix() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Ruta del fichero de auditoría dentro del directorio de estado.
fn ruta_auditoria(dir: &Path) -> PathBuf {
    dir.join("logs").join("auditoria.jsonl")
}

/// Añade una línea JSON a `dir/logs/auditoria.jsonl` con la hora Unix, la
/// acción, su nivel, el ámbito ("ventana"/"total"), si fue con administrador
/// y el resultado. Crea `dir/logs` si falta.
pub fn auditar(
    dir: &Path,
    accion: &str,
    nivel: &str,
    ambito: &str,
    admin: bool,
    resultado: &str,
) -> io::Result<()> {
    let ruta = ruta_auditoria(dir);
    if let Some(padre) = ruta.parent() {
        fs::create_dir_all(padre)?;
    }
    let linea = serde_json::json!({
        "hora": ahora_unix(),
        "accion": accion,
        "nivel": nivel,
        "ambito": ambito,
        "admin": admin,
        "resultado": resultado,
    });
    let mut fichero = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&ruta)?;
    writeln!(fichero, "{linea}")
}

/// Lee las últimas `max` líneas parseadas de la auditoría, en orden
/// cronológico. Líneas vacías o corruptas se saltan; si no hay fichero,
/// devuelve una lista vacía.
pub fn leer_auditoria(dir: &Path, max: usize) -> Vec<serde_json::Value> {
    if max == 0 {
        return Vec::new();
    }
    let texto = match fs::read_to_string(ruta_auditoria(dir)) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let mut entradas: Vec<serde_json::Value> = texto
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    if entradas.len() > max {
        entradas.drain(..entradas.len() - max);
    }
    entradas
}

/// Directorio de estado: junto al ejecutable si se puede saber (portable,
/// como el estado junto al script en la 2.4: config, estado, logs y
/// capturas viajan con el programa); si no, el directorio de trabajo
/// actual, y en último caso ".".
pub fn dir_estado() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(padre) = exe.parent() {
            if !padre.as_os_str().is_empty() {
                return padre.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

// ---------------------------------------------------------------------------
// Tests (directorios temporales hechos a mano, sin crates extra)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static CONTADOR: AtomicU64 = AtomicU64::new(0);

    /// Directorio temporal único para un test; se borra al salir de ámbito
    /// si el test llama a `limpiar` (o queda en /tmp, inofensivo).
    fn dir_temporal() -> PathBuf {
        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "manosegura-estado-test-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn limpiar(dir: &Path) {
        let _ = fs::remove_dir_all(dir);
    }

    // --- Config ---

    #[test]
    fn config_defecto_como_ejemplo_24() {
        let c = Config::default();
        assert_eq!(c.admin_minutos, 15);
        assert_eq!(c.captura_ancho_eco, 960);
        assert_eq!(c.captura_ancho_mini, 480);
        assert_eq!(c.captura_calidad_jpeg, 65);
        assert!(c.captura_sin_cambios);
        assert_eq!(c.confirm_timeout_sec, 20);
        assert_eq!(c.consola_carpeta, "");
        assert!(c.consola_permitidos.is_empty());
        assert!(c.consola_permitidos_admin.is_empty());
        assert_eq!(c.consola_timeout_sec, 60);
        assert!(c.extra_blocked_titles.is_empty());
        assert!(c.indicador_visible);
        assert!(c.mano_guante);
        assert_eq!(c.mano_opacidad, 0.92);
        assert_eq!(c.mano_tamano, 72);
        assert_eq!(c.nivel_maximo, "consola");
        assert!(c.ocultar_zonas.is_empty());
        assert!(c.ojos_ia);
        assert!(!c.requerir_token);
        assert!(c.restaurar_raton);
        assert_eq!(c.sesion_minutos, 30);
        assert_eq!(c.shots_dir, "");
        assert!(!c.solo_lectura);
        assert_eq!(c.target_monitor, "primary");
        assert_eq!(c.total_minutos, 30);
        assert_eq!(c.trust_max_minutes, 60);
    }

    #[test]
    fn config_serde_pascal_case_exacto() {
        // El JSON del ejemplo 2.4 parsea entero y vuelve a salir igual.
        let ejemplo = r#"{"AdminMinutos": 15, "CapturaAnchoEco": 960, "CapturaAnchoMini": 480, "CapturaCalidadJpeg": 65, "CapturaSinCambios": true, "ConfirmTimeoutSec": 20, "ConsolaCarpeta": "", "ConsolaPermitidos": [], "ConsolaPermitidosAdmin": [], "ConsolaTimeoutSec": 60, "ExtraBlockedTitles": [], "Idioma": "es-ES", "IndicadorVisible": true, "ManoGuante": true, "ManoOpacidad": 0.92, "ManoTamano": 72, "NivelMaximo": "consola", "OcultarZonas": [], "OjosIA": true, "RequerirToken": false, "RestaurarRaton": true, "SesionMinutos": 30, "ShotsDir": "", "SoloLectura": false, "TargetMonitor": "primary", "TotalMinutos": 30, "TrustMaxMinutes": 60}"#;
        let c: Config = serde_json::from_str(ejemplo).unwrap();
        let mut esperado_config = Config::default();
        esperado_config.fijar_idioma(Idioma::Es);
        assert_eq!(c, esperado_config);
        assert_eq!(c.idioma(), Idioma::Es);
        let salida = serde_json::to_value(&c).unwrap();
        let esperado: serde_json::Value = serde_json::from_str(ejemplo).unwrap();
        assert_eq!(salida, esperado);
        // OjosIA con mayúsculas exactas, no OjosIa.
        assert!(salida.get("OjosIA").is_some());
        assert!(salida.get("OjosIa").is_none());
    }

    #[test]
    fn config_parcial_rellena_defectos() {
        let c: Config = serde_json::from_str(
            r#"{"NivelMaximo": "ver", "SoloLectura": true, "OcultarZonas": [{"x":0,"y":0,"w":10,"h":10}]}"#,
        )
        .unwrap();
        assert_eq!(c.nivel_maximo, "ver");
        assert!(c.solo_lectura);
        assert_eq!(c.ocultar_zonas, vec![Rect::new(0, 0, 10, 10)]);
        // Lo que falta, del defecto (no ceros).
        assert_eq!(c.captura_ancho_eco, 960);
        assert_eq!(c.mano_opacidad, 0.92);
        assert_eq!(c.target_monitor, "primary");
        // Claves desconocidas se ignoran (compatibilidad hacia adelante).
        let c: Config = serde_json::from_str(r#"{"Inventado": 1, "AdminMinutos": 5}"#).unwrap();
        assert_eq!(c.admin_minutos, 5);
    }

    #[test]
    fn config_cargar_fichero_y_fallos() {
        let dir = dir_temporal();
        // No existe: defecto.
        assert_eq!(Config::cargar(dir.join("no-esta.json")), Config::default());
        // Existe y vale.
        let ruta = dir.join("config.json");
        fs::write(&ruta, r#"{"AdminMinutos": 3, "NivelMaximo": "control"}"#).unwrap();
        let c = Config::cargar(&ruta);
        assert_eq!(c.admin_minutos, 3);
        assert_eq!(c.nivel_maximo(), Nivel::Control);
        // Corrupto: defecto entero, sin caer.
        fs::write(&ruta, "esto no es json").unwrap();
        assert_eq!(Config::cargar(&ruta), Config::default());
        // Tipo equivocado en un campo: también defecto entero.
        fs::write(&ruta, r#"{"AdminMinutos": "quince"}"#).unwrap();
        assert_eq!(Config::cargar(&ruta), Config::default());
        limpiar(&dir);
    }

    #[test]
    fn config_nivel_maximo_invalido_cae_a_ver() {
        let mut c = Config::default();
        assert_eq!(c.nivel_maximo(), Nivel::Consola);
        c.nivel_maximo = "control".to_string();
        assert_eq!(c.nivel_maximo(), Nivel::Control);
        c.nivel_maximo = "total".to_string();
        assert_eq!(c.nivel_maximo(), Nivel::Ver);
        c.nivel_maximo = String::new();
        assert_eq!(c.nivel_maximo(), Nivel::Ver);
    }

    #[test]
    fn config_idioma_nuevo_y_migracion_idioma_en() {
        // Sin campo: español de España.
        assert_eq!(Config::default().idioma(), Idioma::Es);
        // Campo nuevo con los cuatro códigos.
        for (json, idioma) in [
            (r#"{"Idioma": "es-ES"}"#, Idioma::Es),
            (r#"{"Idioma": "en"}"#, Idioma::En),
            (r#"{"Idioma": "zh-CN"}"#, Idioma::Zh),
            (r#"{"Idioma": "ja"}"#, Idioma::Ja),
            (r#"{"idioma": "zh-cn"}"#, Idioma::Zh),
        ] {
            let c: Config = serde_json::from_str(json).unwrap();
            assert_eq!(c.idioma(), idioma, "{json}");
        }
        // Migración: config antigua con idioma_en (snake o PascalCase).
        let c: Config = serde_json::from_str(r#"{"idioma_en": true}"#).unwrap();
        assert_eq!(c.idioma(), Idioma::En);
        let c: Config = serde_json::from_str(r#"{"IdiomaEn": true}"#).unwrap();
        assert_eq!(c.idioma(), Idioma::En);
        let c: Config = serde_json::from_str(r#"{"idioma_en": false}"#).unwrap();
        assert_eq!(c.idioma(), Idioma::Es);
        // El campo nuevo manda sobre el antiguo.
        let c: Config =
            serde_json::from_str(r#"{"Idioma": "ja", "idioma_en": true}"#).unwrap();
        assert_eq!(c.idioma(), Idioma::Ja);
        // Código no reconocido: se cae a la migración y luego a español.
        let c: Config =
            serde_json::from_str(r#"{"Idioma": "fr", "idioma_en": true}"#).unwrap();
        assert_eq!(c.idioma(), Idioma::En);
        let c: Config = serde_json::from_str(r#"{"Idioma": "fr"}"#).unwrap();
        assert_eq!(c.idioma(), Idioma::Es);
    }

    #[test]
    fn config_guardar_idioma_migra_y_conserva_el_resto() {
        let dir = dir_temporal();
        let ruta = dir.join("config.json");
        fs::write(&ruta, r#"{"idioma_en": true, "AdminMinutos": 7}"#).unwrap();
        let mut c = Config::cargar(&ruta);
        assert_eq!(c.idioma(), Idioma::En);
        c.fijar_idioma(Idioma::Zh);
        c.guardar(&ruta).unwrap();
        let texto = fs::read_to_string(&ruta).unwrap();
        assert!(texto.contains("\"Idioma\": \"zh-CN\""), "{texto}");
        assert!(!texto.contains("idioma_en"), "el campo antiguo desaparece: {texto}");
        assert!(!texto.contains("IdiomaEn"), "{texto}");
        let recargada = Config::cargar(&ruta);
        assert_eq!(recargada.idioma(), Idioma::Zh);
        assert_eq!(recargada.admin_minutos, 7, "el resto de la config se conserva");
        limpiar(&dir);
    }

    // --- Estado ---

    #[test]
    fn estado_defecto_sin_modos() {
        let e = Estado::default();
        assert!(!e.pausada && !e.desactivada);
        assert_eq!(e.nivel_sesion, None);
        assert!(!e.total_activo(1000.0));
        assert!(!e.admin_activo(1000.0));
        assert!(!e.sesion_valida(Nivel::Ver, 1000.0));
        assert_eq!(e.situacion(1000.0), "activa");
        assert_eq!(e.gesto, "oculta");
        assert!(!e.mano_activa);
    }

    #[test]
    fn estado_guardar_y_cargar_ida_y_vuelta() {
        let dir = dir_temporal();
        let mut e = Estado::default();
        e.nivel_sesion = Some(Nivel::Control);
        e.sesion_hasta = 2000.0;
        e.total_hasta = 3000.0;
        e.monitor = Some(1);
        e.ventana_titulo = "Bloc de notas".to_string();
        e.ventana_rect = Some(Rect::new(10, 20, 800, 600));
        e.mano_activa = true;
        e.gesto = "mirar".to_string();
        e.mano_x = 400;
        e.mano_y = 300;
        e.ahorro_bytes_total = 123_456;
        e.capturas = 7;
        e.ultimo_hash = "abc123".to_string();
        e.guardar(&dir).unwrap();
        assert!(dir.join("estado.json").exists());
        assert!(!dir.join("estado.json.tmp").exists());
        let cargado = Estado::cargar(&dir);
        assert_eq!(cargado, e);
        limpiar(&dir);
    }

    #[test]
    fn estado_cargar_ausente_o_corrupto() {
        let dir = dir_temporal();
        assert_eq!(Estado::cargar(&dir), Estado::default());
        fs::write(dir.join("estado.json"), "{roto").unwrap();
        assert_eq!(Estado::cargar(&dir), Estado::default());
        // Parcial: lo que falta, por defecto.
        fs::write(
            dir.join("estado.json"),
            r#"{"pausada": true, "nivel_sesion": "consola", "capturas": 3}"#,
        )
        .unwrap();
        let e = Estado::cargar(&dir);
        assert!(e.pausada);
        assert_eq!(e.nivel_sesion, Some(Nivel::Consola));
        assert_eq!(e.capturas, 3);
        assert_eq!(e.gesto, "oculta");
        limpiar(&dir);
    }

    #[test]
    fn estado_guardar_crea_directorio() {
        let dir = dir_temporal().join("sub").join("estado");
        Estado::default().guardar(&dir).unwrap();
        assert!(dir.join("estado.json").exists());
        limpiar(dir.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn estado_modos_caducan() {
        let mut e = Estado::default();
        e.total_hasta = 2000.0;
        e.admin_hasta = 1500.0;
        assert!(e.total_activo(1000.0));
        assert!(e.admin_activo(1000.0));
        assert!(!e.admin_activo(1500.0));
        assert!(!e.total_activo(2000.0));
        assert!(!e.total_activo(3000.0));
    }

    #[test]
    fn estado_sesion_valida_niveles_y_pausa() {
        let mut e = Estado::default();
        e.nivel_sesion = Some(Nivel::Control);
        e.sesion_hasta = 2000.0;
        assert!(e.sesion_valida(Nivel::Ver, 1000.0));
        assert!(e.sesion_valida(Nivel::Control, 1000.0));
        assert!(!e.sesion_valida(Nivel::Consola, 1000.0));
        assert!(!e.sesion_valida(Nivel::Ver, 2000.0)); // caducada
        e.pausada = true;
        assert!(!e.sesion_valida(Nivel::Ver, 1000.0));
        e.pausada = false;
        e.desactivada = true;
        assert!(!e.sesion_valida(Nivel::Ver, 1000.0));
    }

    #[test]
    fn estado_panico_apaga_todo() {
        let mut e = Estado::default();
        e.nivel_sesion = Some(Nivel::Consola);
        e.sesion_hasta = 9999.0;
        e.total_hasta = 9999.0;
        e.admin_hasta = 9999.0;
        e.mano_activa = true;
        e.gesto = "pellizco".to_string();
        e.panico();
        assert!(e.desactivada);
        assert_eq!(e.nivel_sesion, None);
        assert!(!e.total_activo(1000.0));
        assert!(!e.admin_activo(1000.0));
        assert!(!e.sesion_valida(Nivel::Ver, 1000.0));
        assert!(!e.mano_activa);
        assert_eq!(e.gesto, "oculta");
        assert_eq!(e.situacion(1000.0), "desactivada");
    }

    #[test]
    fn estado_situacion() {
        let mut e = Estado::default();
        assert_eq!(e.situacion(0.0), "activa");
        e.pausada = true;
        assert_eq!(e.situacion(0.0), "pausa");
        e.desactivada = true;
        assert_eq!(e.situacion(0.0), "desactivada");
    }

    // --- tiempo, auditoría, directorio ---

    #[test]
    fn ahora_unix_es_presente() {
        let ahora = ahora_unix();
        // Después de 2024 y antes de 2100, holgadamente.
        assert!(ahora > 1_700_000_000.0, "{ahora}");
        assert!(ahora < 4_100_000_000.0, "{ahora}");
    }

    #[test]
    fn auditoria_escribe_y_lee_ultimas() {
        let dir = dir_temporal();
        auditar(&dir, "click", "control", "ventana", false, "hecho").unwrap();
        auditar(&dir, "console", "consola", "ventana", false, "confirmado").unwrap();
        auditar(&dir, "console", "consola", "total", true, "hecho").unwrap();
        assert!(dir.join("logs").join("auditoria.jsonl").exists());

        let todas = leer_auditoria(&dir, 10);
        assert_eq!(todas.len(), 3);
        assert_eq!(todas[0]["accion"], "click");
        assert_eq!(todas[0]["nivel"], "control");
        assert_eq!(todas[0]["ambito"], "ventana");
        assert_eq!(todas[0]["admin"], false);
        assert_eq!(todas[0]["resultado"], "hecho");
        assert!(todas[0]["hora"].as_f64().unwrap() > 1_700_000_000.0);
        assert_eq!(todas[2]["admin"], true);

        let ultimas = leer_auditoria(&dir, 2);
        assert_eq!(ultimas.len(), 2);
        assert_eq!(ultimas[0]["resultado"], "confirmado");
        assert_eq!(ultimas[1]["ambito"], "total");
        assert!(leer_auditoria(&dir, 0).is_empty());
        limpiar(&dir);
    }

    #[test]
    fn auditoria_ausente_y_lineas_corruptas() {
        let dir = dir_temporal();
        assert!(leer_auditoria(&dir, 5).is_empty());
        auditar(&dir, "screenshot", "ver", "ventana", false, "hecho").unwrap();
        // Una línea corrupta en medio no rompe la lectura.
        let ruta = dir.join("logs").join("auditoria.jsonl");
        let mut texto = fs::read_to_string(&ruta).unwrap();
        texto.push_str("esto no es json\n\n");
        fs::write(&ruta, texto).unwrap();
        auditar(&dir, "click", "control", "ventana", false, "hecho").unwrap();
        let entradas = leer_auditoria(&dir, 10);
        assert_eq!(entradas.len(), 2);
        assert_eq!(entradas[1]["accion"], "click");
        limpiar(&dir);
    }

    #[test]
    fn dir_estado_no_vacio() {
        let d = dir_estado();
        assert!(!d.as_os_str().is_empty(), "{d:?}");
    }
}
