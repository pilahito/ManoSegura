//! Idiomas del panel de ManoSegura: español (es-ES, predeterminado),
//! inglés, chino simplificado (zh-CN) y japonés (ja).
//!
//! Todas las cadenas visibles del panel viven en tablas por idioma con las
//! mismas claves ([`ES`], [`EN`], [`ZH`], [`JA`]); el panel las pide con
//! [`texto`]. Los tests garantizan que las cuatro tablas tienen exactamente
//! las mismas claves, sin duplicados y sin valores vacíos. Los nombres
//! propios (ManoSegura) y los comandos (`screenshot eco`, `click-eco`…)
//! no se traducen.
//!
//! La fuente CJK no se incrusta en el repo: se busca una del sistema
//! (Noto Sans CJK / WenQuanYi / Source Han en Linux; Microsoft YaHei,
//! Yu Gothic o MS Gothic en Windows) y se carga en egui como reserva de
//! las familias proporcional y monoespaciada. Si no hay ninguna,
//! [`aviso_fuente_cjk`] da el texto claro para el panel con el paquete a
//! instalar según el sistema.

use std::path::{Path, PathBuf};

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, Id};

use crate::logica::Gesto;

// ---------------------------------------------------------------------------
// Idioma
// ---------------------------------------------------------------------------

/// Idioma de la interfaz. El predeterminado es español de España.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Idioma {
    #[default]
    Es,
    En,
    Zh,
    Ja,
}

impl Idioma {
    /// Los cuatro idiomas, en el orden del selector del panel.
    pub const TODOS: [Idioma; 4] = [Idioma::Es, Idioma::En, Idioma::Zh, Idioma::Ja];

    /// Código que se guarda en `config.json` (campo `Idioma`).
    pub fn codigo(self) -> &'static str {
        match self {
            Idioma::Es => "es-ES",
            Idioma::En => "en",
            Idioma::Zh => "zh-CN",
            Idioma::Ja => "ja",
        }
    }

    /// Nombre del idioma en su propio idioma, para el selector.
    pub fn nombre_nativo(self) -> &'static str {
        match self {
            Idioma::Es => "Español",
            Idioma::En => "English",
            Idioma::Zh => "简体中文",
            Idioma::Ja => "日本語",
        }
    }

    /// Desde un código de config («es-ES», «en», «zh-CN», «ja» y variantes
    /// razonables). `None` si no se reconoce: quien llama decide el
    /// respaldo (migración o español), nunca se adivina otro idioma.
    pub fn desde_codigo(codigo: &str) -> Option<Idioma> {
        let limpio = codigo.trim().to_lowercase().replace('_', "-");
        match limpio.as_str() {
            "es" | "es-es" | "espanol" | "español" | "spanish" => Some(Idioma::Es),
            "en" | "en-us" | "en-gb" | "english" | "ingles" | "inglés" => Some(Idioma::En),
            "zh" | "zh-cn" | "zh-hans" | "zh-hans-cn" | "chinese" | "chino" | "简体中文"
            | "中文" => Some(Idioma::Zh),
            "ja" | "ja-jp" | "japanese" | "japones" | "japonés" | "日本語" | "日本语" => {
                Some(Idioma::Ja)
            }
            _ => None,
        }
    }

    /// Migración del campo antiguo `idioma_en` (bool) de configs previas:
    /// `true` era inglés, `false` español.
    pub fn desde_idioma_en(en: bool) -> Idioma {
        if en {
            Idioma::En
        } else {
            Idioma::Es
        }
    }


    /// Tabla de cadenas de este idioma.
    fn tabla(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Idioma::Es => ES,
            Idioma::En => EN,
            Idioma::Zh => ZH,
            Idioma::Ja => JA,
        }
    }
}

/// Texto del panel para `clave` en `idioma`. Si la clave no existiera
/// (error de programación; los tests cubren las tablas), se cae al español
/// y, en último caso, se devuelve la propia clave para que se vea el fallo
/// en vez de un hueco en blanco.
pub fn texto(idioma: Idioma, clave: &'static str) -> &'static str {
    idioma
        .tabla()
        .iter()
        .find(|(k, _)| *k == clave)
        .map(|(_, v)| *v)
        .unwrap_or_else(|| {
            ES.iter()
                .find(|(k, _)| *k == clave)
                .map(|(_, v)| *v)
                .unwrap_or(clave)
        })
}

/// Nombre corto del gesto en el idioma del panel. (El de `mano.rs` es solo
/// español y ese fichero no se toca aquí; estas son las cadenas del panel.)
pub fn nombre_gesto(idioma: Idioma, gesto: Gesto) -> &'static str {
    texto(
        idioma,
        match gesto {
            Gesto::Abierta => "gesto_abierta",
            Gesto::Senalar => "gesto_senalar",
            Gesto::Pellizco => "gesto_pellizco",
            Gesto::Agarrar => "gesto_agarrar",
            Gesto::Rueda => "gesto_rueda",
            Gesto::Teclado => "gesto_teclado",
            Gesto::Mirar => "gesto_mirar",
            Gesto::Espera => "gesto_espera",
            Gesto::Oculta => "gesto_oculta",
        },
    )
}

/// Qué está haciendo la IA cuando se ve este gesto, en el idioma del panel.
pub fn descripcion_gesto(idioma: Idioma, gesto: Gesto) -> &'static str {
    texto(
        idioma,
        match gesto {
            Gesto::Abierta => "gesto_abierta_desc",
            Gesto::Senalar => "gesto_senalar_desc",
            Gesto::Pellizco => "gesto_pellizco_desc",
            Gesto::Agarrar => "gesto_agarrar_desc",
            Gesto::Rueda => "gesto_rueda_desc",
            Gesto::Teclado => "gesto_teclado_desc",
            Gesto::Mirar => "gesto_mirar_desc",
            Gesto::Espera => "gesto_espera_desc",
            Gesto::Oculta => "gesto_oculta_desc",
        },
    )
}

/// Traduce un dato conocido que llega en español desde la auditoría o el
/// estado (resultados y «mirando a…» escritos por los comandos) para
/// mostrarlo en el panel. Lo desconocido —títulos de ventana, nombres de
/// monitor, comandos— se devuelve tal cual: son datos, no interfaz.
pub fn traducir_dato_conocido(idioma: Idioma, dato: &str) -> String {
    let clave = match dato {
        "ok" => Some("resultado_ok"),
        "pausada por el dueño" => Some("resultado_pausada"),
        "reanudada por el dueño" => Some("resultado_reanudada"),
        "reactivada por el dueño" => Some("resultado_reactivada"),
        "control total apagado por el dueño" => Some("resultado_total_apagado"),
        "control total activado por el dueño" => Some("resultado_total_activado"),
        "administrador apagado por el dueño" => Some("resultado_admin_apagado"),
        "administrador activado por el dueño" => Some("resultado_admin_activado"),
        "monitor de trabajo elegido por el dueño" => Some("resultado_monitor_elegido"),
        "mano visible" => Some("resultado_mano_visible"),
        "mano oculta" => Some("mano_oculta"),
        "ojos activados" => Some("resultado_ojos_activados"),
        "ojos desactivados" => Some("ojos_desactivados"),
        "pánico: desactivada" => Some("resultado_panico"),
        "sesión de confianza cerrada por el dueño" => Some("resultado_sesion_cerrada"),
        "cancelado por el dueño" => Some("resultado_cancelado"),
        "bloqueado" => Some("resultado_bloqueado"),
        "destructivo cancelado" => Some("resultado_destructivo_cancelado"),
        "modo activado por el dueño" => Some("resultado_modo_activado"),
        "modo apagado por el dueño" => Some("resultado_modo_apagado"),
        "activación cancelada" => Some("resultado_activacion_cancelada"),
        "pidiendo permiso al dueño" => Some("dato_pidiendo_permiso"),
        "moviendo la mano de la IA" => Some("dato_moviendo_mano"),
        "clic de la IA" => Some("dato_clic"),
        "arrastrando" => Some("gesto_agarrar"),
        "rueda" => Some("gesto_rueda"),
        "escribiendo" => Some("dato_escribiendo"),
        "consola" => Some("nivel_consola"),
        "árbol de elementos" => Some("dato_arbol"),
        _ => None,
    };
    if let Some(clave) = clave {
        return texto(idioma, clave).to_string();
    }
    if let Some(motivo) = dato.strip_prefix("administrador no concedido: ") {
        return texto(idioma, "resultado_admin_no_concedido").replace("{motivo}", motivo);
    }
    if let Some(nombre) = dato.strip_prefix("monitor ") {
        let nombre = nombre.strip_suffix(" (control total)").unwrap_or(nombre);
        return texto(idioma, "dato_monitor").replace("{nombre}", nombre);
    }
    if let Some(ventana) = dato
        .strip_prefix("ventana «")
        .and_then(|resto| resto.strip_suffix('»'))
    {
        return texto(idioma, "dato_ventana").replace("{nombre}", ventana);
    }
    if let Some(app) = dato.strip_prefix("abriendo ") {
        return texto(idioma, "dato_abriendo").replace("{nombre}", app);
    }
    dato.to_string()
}

// ---------------------------------------------------------------------------
// Tablas de cadenas (mismas claves y mismo orden en las cuatro)
// ---------------------------------------------------------------------------

/// Español de España (predeterminado).
pub const ES: &[(&str, &str)] = &[
    ("titulo_panel", "ManoSegura — panel del dueño"),
    ("titulo_overlay", "ManoSegura — mano de la IA"),
    ("lema", "Una ventana. Un monitor. Tu permiso. Pocos tokens."),
    ("pie_local", "Todo ocurre en tu PC: sin nube, sin cuentas. La contraseña, si hace falta, la escribes tú en el aviso del sistema."),
    ("idioma_etiqueta", "Idioma"),
    ("estado_activa", "ACTIVA"),
    ("estado_pausa", "EN PAUSA"),
    ("estado_espera", "ESPERANDO PERMISO"),
    ("estado_desactivada", "DESACTIVADA"),
    ("estado_inactiva", "INACTIVA"),
    ("chip_control_total", "CONTROL TOTAL"),
    ("chip_confinado", "Confinado a una ventana y un monitor"),
    ("chip_administrador", "ADMINISTRADOR"),
    ("chip_sin_admin", "Sin privilegios de administrador"),
    ("sesion", "Sesión"),
    ("permiso_por_accion", "Permiso por acción"),
    ("nivel_maximo", "Nivel máximo"),
    ("monitor_titulo", "MONITOR DE TRABAJO"),
    ("sin_lectura", "Sin lectura"),
    ("sin_monitores", "La plataforma no ha devuelto monitores en este equipo."),
    ("principal_sufijo", " · principal"),
    ("otro_monitor_libre", "El otro monitor queda libre para ti."),
    ("ventana_titulo", "VENTANA AUTORIZADA"),
    ("sin_ventana", "Sin ventana todavía"),
    ("ia_pedira_permiso_ventana", "La IA pedirá permiso antes de enfocarla."),
    ("control_total_fuera", "Control total activo: puede actuar fuera de esta ventana."),
    ("solo_esta_ventana", "Solo esta ventana recibe acciones."),
    ("zona_autorizada", "zona autorizada"),
    ("ventana_autorizada", "Ventana autorizada"),
    ("nivel_sesion_titulo", "NIVEL Y SESIÓN"),
    ("sesion_titulo", "Sesión {nivel}"),
    ("sesion_caduca_info", "Hasta que caduque, las acciones de este nivel no piden permiso."),
    ("sin_sesion_info", "Sin sesión de confianza: la IA pregunta antes de cada acción."),
    ("nivel_maximo_linea", "Nivel máximo: {nivel}"),
    ("solo_lectura_sufijo", " · solo lectura"),
    ("nivel_ver", "Ver"),
    ("nivel_control", "Control"),
    ("nivel_consola", "Consola"),
    ("mano_ojos_titulo", "MANO Y OJOS DE LA IA"),
    ("mano_guante", "Mano guante"),
    ("ojos", "Ojos"),
    ("gesto_actual", "Gesto: {gesto}"),
    ("mirando_linea", "Mirando a: {valor}"),
    ("nada_ahora", "nada ahora"),
    ("ultima_accion_linea", "Última acción: {valor} · ({x}, {y})"),
    ("ahorro_titulo", "AHORRO DE TOKENS"),
    ("ahorrados", "ahorrados"),
    ("ahorro_frente", "frente a enviar la captura completa cada vez"),
    ("capturas_chip", "{n} capturas"),
    ("eco_linea", "eco · mini · zoom · sin-cambios"),
    ("lo_que_ve_titulo", "LO QUE VE LA IA"),
    ("escena_ultima", "ESCENA · ÚLTIMA CAPTURA REGISTRADA"),
    ("vista_previa_sin_captura", "VISTA PREVIA · SIN CAPTURA REAL"),
    ("mano_oculta", "Mano oculta"),
    ("ojos_desactivados", "ojos desactivados"),
    ("control_total", "Control total"),
    ("control_total_desc", "La IA podrá actuar en todo el equipo, no solo en la ventana y el monitor autorizados."),
    ("administrador", "Administrador"),
    ("administrador_desc", "La IA podrá pedir privilegios de administrador. Tu contraseña la escribes tú en el aviso del sistema; ManoSegura nunca la ve."),
    ("activo_caduca", "ACTIVO · caduca en {tiempo}"),
    ("apagado_se_activa", "Apagado · se activa {minutos} min con tu confirmación"),
    ("reanudar", "Reanudar"),
    ("pausar", "Pausar"),
    ("panico_boton", "PÁNICO"),
    ("cerrar_sesion_boton", "Cerrar sesión"),
    ("reactivar", "Reactivar"),
    ("registro_titulo", "REGISTRO RECIENTE"),
    ("registro_vacio", "Todavía no hay actividad registrada."),
    ("registro_total", "total"),
    ("registro_admin", "admin"),
    ("ahora", "ahora"),
    ("hace_min", "hace {n} min"),
    ("hace_horas", "hace {n} h"),
    ("hace_dias", "hace {n} d"),
    ("panico_titulo", "¿Pánico?"),
    ("panico_cuerpo", "ManoSegura se desactivará al instante: se cancelan la sesión, el control total y el administrador. Podrás reactivarla cuando quieras."),
    ("si_desactivar", "Sí, desactivar"),
    ("total_titulo", "¿Activar el control total?"),
    ("total_cuerpo", "La IA podrá actuar en todo el equipo, fuera de la ventana y el monitor autorizados, hasta que caduque o lo apagues."),
    ("admin_titulo", "¿Activar el administrador?"),
    ("admin_cuerpo", "La IA podrá pedir privilegios de administrador hasta que caduque o lo apagues. Tu contraseña la escribes tú en el aviso del sistema; ManoSegura nunca la ve ni la guarda."),
    ("si_activar", "Sí, activar"),
    ("cerrar_sesion_titulo", "¿Cerrar la sesión de confianza?"),
    ("cerrar_sesion_cuerpo", "La IA volverá a pedirte permiso antes de cada acción."),
    ("si_cerrar", "Sí, cerrar"),
    ("caducara_en", "Caducará en {minutos} minutos"),
    ("cancelar", "Cancelar"),
    ("gesto_abierta", "Mano abierta"),
    ("gesto_abierta_desc", "Se desplaza por la ventana autorizada sin tocar nada."),
    ("gesto_senalar", "Señalar"),
    ("gesto_senalar_desc", "Apunta al elemento que va a usar, antes de actuar."),
    ("gesto_pellizco", "Pellizco"),
    ("gesto_pellizco_desc", "Hace clic en el punto que está mirando."),
    ("gesto_agarrar", "Agarrar"),
    ("gesto_agarrar_desc", "Arrastra un elemento de un punto a otro."),
    ("gesto_rueda", "Rueda"),
    ("gesto_rueda_desc", "Desplaza el contenido con la rueda del ratón."),
    ("gesto_teclado", "Teclado"),
    ("gesto_teclado_desc", "Escribe texto o pulsa una combinación de teclas."),
    ("gesto_mirar", "Mirar"),
    ("gesto_mirar_desc", "Lee la pantalla: captura, árbol de elementos o estado."),
    ("gesto_espera", "En espera"),
    ("gesto_espera_desc", "Mano en alto: espera tu permiso para continuar."),
    ("gesto_oculta", "Oculta"),
    ("gesto_oculta_desc", "La mano no se muestra en pantalla."),
    ("gestos_titulo_sufijo", "  ·  los gestos de la mano"),
    ("gestos_subtitulo", "La mano guante con ojos sigue el punto de acción desde arriba, sin taparlo y sin tocar tu ratón."),
    ("gestos_pie", "En espera, la mano se levanta y mira de frente: pide tu permiso antes de seguir."),
    ("portada_chip", "MANO REMOTA SEGURA PARA IA · SAFE AI HAND"),
    ("portada_descripcion", "Tu asistente de IA ve y actúa solo donde tú le dejas: una ventana autorizada en un monitor de trabajo, con permiso por acción o sesión con caducidad, botón de pánico y registro de todo lo que hace. Sin nube y sin cuentas: todo ocurre en tu PC."),
    ("rasgo_confinado_titulo", "Confinado de verdad"),
    ("rasgo_confinado_desc", "Una ventana y un monitor; el resto de tu equipo queda fuera de su alcance."),
    ("rasgo_permiso_titulo", "Tu permiso, siempre"),
    ("rasgo_permiso_desc", "Consentimiento por acción, sesiones con caducidad, control total y administrador solo si tú los activas."),
    ("rasgo_tokens_titulo", "Pocos tokens"),
    ("rasgo_tokens_desc", "Capturas eco, mini y zoom, y «sin cambios» cuando la pantalla no se mueve."),
    ("portada_aceptar", "Aceptar"),
    ("portada_pie", "Todo ocurre en tu PC · Sin nube · Sin cuentas · Español / English / 简体中文 / 日本語"),
    ("fuente_cjk_titulo", "Falta una fuente con caracteres chinos y japoneses"),
    ("fuente_cjk_linux", "El selector y los idiomas 简体中文 / 日本語 se verán como cuadros hasta instalarla. Instala el paquete con: {comando} y reinicia el panel."),
    ("fuente_cjk_windows", "El selector y los idiomas 简体中文 / 日本語 se verán como cuadros hasta instalarla. En Windows: Configuración → Hora e idioma → Idioma y región → Añadir un idioma: chino (simplificado) o japonés, con su paquete de idioma, y reinicia el panel."),
    ("fuente_cjk_generico", "El selector y los idiomas 简体中文 / 日本語 se verán como cuadros hasta instalarla. Instala una fuente CJK del sistema (Arch/CachyOS: noto-fonts-cjk; Debian/Ubuntu: fonts-noto-cjk) y reinicia el panel."),
    ("resultado_ok", "ok"),
    ("resultado_pausada", "pausada por el dueño"),
    ("resultado_reanudada", "reanudada por el dueño"),
    ("resultado_reactivada", "reactivada por el dueño"),
    ("resultado_total_apagado", "control total apagado por el dueño"),
    ("resultado_total_activado", "control total activado por el dueño"),
    ("resultado_admin_apagado", "administrador apagado por el dueño"),
    ("resultado_admin_activado", "administrador activado por el dueño"),
    ("resultado_admin_no_concedido", "administrador no concedido: {motivo}"),
    ("resultado_monitor_elegido", "monitor de trabajo elegido por el dueño"),
    ("resultado_mano_visible", "mano visible"),
    ("resultado_ojos_activados", "ojos activados"),
    ("resultado_panico", "pánico: desactivada"),
    ("resultado_sesion_cerrada", "sesión de confianza cerrada por el dueño"),
    ("resultado_cancelado", "cancelado por el dueño"),
    ("resultado_bloqueado", "bloqueado"),
    ("resultado_destructivo_cancelado", "destructivo cancelado"),
    ("resultado_modo_activado", "modo activado por el dueño"),
    ("resultado_modo_apagado", "modo apagado por el dueño"),
    ("resultado_activacion_cancelada", "activación cancelada"),
    ("dato_pidiendo_permiso", "pidiendo permiso al dueño"),
    ("dato_moviendo_mano", "moviendo la mano de la IA"),
    ("dato_clic", "clic de la IA"),
    ("dato_escribiendo", "escribiendo"),
    ("dato_arbol", "árbol de elementos"),
    ("dato_monitor", "monitor {nombre}"),
    ("dato_ventana", "ventana «{nombre}»"),
    ("dato_abriendo", "abriendo {nombre}"),
];

/// Inglés.
pub const EN: &[(&str, &str)] = &[
    ("titulo_panel", "ManoSegura — owner panel"),
    ("titulo_overlay", "ManoSegura — AI hand"),
    ("lema", "One window. One monitor. Your permission. Few tokens."),
    ("pie_local", "Everything stays on your PC: no cloud, no accounts. If a password is needed, you type it in the system prompt."),
    ("idioma_etiqueta", "Language"),
    ("estado_activa", "ACTIVE"),
    ("estado_pausa", "PAUSED"),
    ("estado_espera", "WAITING FOR PERMISSION"),
    ("estado_desactivada", "DISABLED"),
    ("estado_inactiva", "INACTIVE"),
    ("chip_control_total", "FULL CONTROL"),
    ("chip_confinado", "Confined to one window and monitor"),
    ("chip_administrador", "ADMINISTRATOR"),
    ("chip_sin_admin", "No administrator privileges"),
    ("sesion", "Session"),
    ("permiso_por_accion", "Permission per action"),
    ("nivel_maximo", "Maximum level"),
    ("monitor_titulo", "WORK MONITOR"),
    ("sin_lectura", "No reading"),
    ("sin_monitores", "The platform returned no monitors on this computer."),
    ("principal_sufijo", " · primary"),
    ("otro_monitor_libre", "Your other monitor stays free for you."),
    ("ventana_titulo", "AUTHORIZED WINDOW"),
    ("sin_ventana", "No window yet"),
    ("ia_pedira_permiso_ventana", "The AI will ask permission before focusing it."),
    ("control_total_fuera", "Full control is on: it may act outside this window."),
    ("solo_esta_ventana", "Only this window receives actions."),
    ("zona_autorizada", "authorized area"),
    ("ventana_autorizada", "Authorized window"),
    ("nivel_sesion_titulo", "LEVEL & SESSION"),
    ("sesion_titulo", "Session {nivel}"),
    ("sesion_caduca_info", "Until it expires, actions at this level need no permission."),
    ("sin_sesion_info", "No trust session: the AI asks before every action."),
    ("nivel_maximo_linea", "Maximum level: {nivel}"),
    ("solo_lectura_sufijo", " · read only"),
    ("nivel_ver", "View"),
    ("nivel_control", "Control"),
    ("nivel_consola", "Console"),
    ("mano_ojos_titulo", "AI HAND & EYES"),
    ("mano_guante", "Glove hand"),
    ("ojos", "Eyes"),
    ("gesto_actual", "Gesture: {gesto}"),
    ("mirando_linea", "Looking at: {valor}"),
    ("nada_ahora", "nothing right now"),
    ("ultima_accion_linea", "Last action: {valor} · ({x}, {y})"),
    ("ahorro_titulo", "TOKEN SAVINGS"),
    ("ahorrados", "saved"),
    ("ahorro_frente", "versus sending the full screenshot every time"),
    ("capturas_chip", "{n} screenshots"),
    ("eco_linea", "eco · mini · zoom · unchanged"),
    ("lo_que_ve_titulo", "WHAT THE AI SEES"),
    ("escena_ultima", "SCENE · LAST RECORDED SHOT"),
    ("vista_previa_sin_captura", "PREVIEW · NO REAL SHOT YET"),
    ("mano_oculta", "Hand hidden"),
    ("ojos_desactivados", "eyes off"),
    ("control_total", "Full control"),
    ("control_total_desc", "The AI may act across the whole computer, not only in the authorized window and monitor."),
    ("administrador", "Administrator"),
    ("administrador_desc", "The AI may request administrator privileges. You type your password in the system prompt; ManoSegura never sees it."),
    ("activo_caduca", "ON · expires in {tiempo}"),
    ("apagado_se_activa", "Off · turns on for {minutos} min with your confirmation"),
    ("reanudar", "Resume"),
    ("pausar", "Pause"),
    ("panico_boton", "PANIC"),
    ("cerrar_sesion_boton", "End session"),
    ("reactivar", "Re-enable"),
    ("registro_titulo", "RECENT ACTIVITY"),
    ("registro_vacio", "No activity recorded yet."),
    ("registro_total", "total"),
    ("registro_admin", "admin"),
    ("ahora", "now"),
    ("hace_min", "{n} min ago"),
    ("hace_horas", "{n} h ago"),
    ("hace_dias", "{n} d ago"),
    ("panico_titulo", "Panic?"),
    ("panico_cuerpo", "ManoSegura will switch off immediately: session, full control and administrator are cancelled. You can re-enable it any time."),
    ("si_desactivar", "Yes, disable"),
    ("total_titulo", "Turn on full control?"),
    ("total_cuerpo", "The AI may act across the whole computer, outside the authorized window and monitor, until it expires or you turn it off."),
    ("admin_titulo", "Turn on administrator?"),
    ("admin_cuerpo", "The AI may request administrator privileges until it expires or you turn it off. You type your password in the system prompt; ManoSegura never sees or stores it."),
    ("si_activar", "Yes, turn on"),
    ("cerrar_sesion_titulo", "End the trust session?"),
    ("cerrar_sesion_cuerpo", "The AI will ask your permission before every action again."),
    ("si_cerrar", "Yes, end it"),
    ("caducara_en", "Expires in {minutos} minutes"),
    ("cancelar", "Cancel"),
    ("gesto_abierta", "Open hand"),
    ("gesto_abierta_desc", "Moves around the authorized window without touching anything."),
    ("gesto_senalar", "Pointing"),
    ("gesto_senalar_desc", "Points at the element it is about to use, before acting."),
    ("gesto_pellizco", "Pinch"),
    ("gesto_pellizco_desc", "Clicks the point it is looking at."),
    ("gesto_agarrar", "Grabbing"),
    ("gesto_agarrar_desc", "Drags an element from one point to another."),
    ("gesto_rueda", "Scroll wheel"),
    ("gesto_rueda_desc", "Scrolls the content with the mouse wheel."),
    ("gesto_teclado", "Keyboard"),
    ("gesto_teclado_desc", "Types text or presses a key combination."),
    ("gesto_mirar", "Looking"),
    ("gesto_mirar_desc", "Reads the screen: screenshot, element tree or status."),
    ("gesto_espera", "Waiting"),
    ("gesto_espera_desc", "Hand raised: waiting for your permission to continue."),
    ("gesto_oculta", "Hidden"),
    ("gesto_oculta_desc", "The hand is not shown on screen."),
    ("gestos_titulo_sufijo", "  ·  hand gestures"),
    ("gestos_subtitulo", "The gloved hand with eyes follows the action point from above, without covering it or touching your mouse."),
    ("gestos_pie", "When waiting, the hand rises and looks straight at you: it asks your permission before continuing."),
    ("portada_chip", "SAFE AI HAND · MANO REMOTA SEGURA PARA IA"),
    ("portada_descripcion", "Your AI assistant sees and acts only where you allow it: one authorized window on one work monitor, with permission per action or an expiring session, a panic button and a record of everything it does. No cloud, no accounts: everything stays on your PC."),
    ("rasgo_confinado_titulo", "Really confined"),
    ("rasgo_confinado_desc", "One window and one monitor; the rest of your computer stays out of its reach."),
    ("rasgo_permiso_titulo", "Your permission, always"),
    ("rasgo_permiso_desc", "Consent per action, expiring sessions, full control and administrator only if you turn them on."),
    ("rasgo_tokens_titulo", "Few tokens"),
    ("rasgo_tokens_desc", "Eco, mini and zoom screenshots, and \"unchanged\" when the screen does not move."),
    ("portada_aceptar", "Accept"),
    ("portada_pie", "Everything stays on your PC · No cloud · No accounts · Español / English / 简体中文 / 日本語"),
    ("fuente_cjk_titulo", "A font with Chinese and Japanese characters is missing"),
    ("fuente_cjk_linux", "The selector and the 简体中文 / 日本語 languages will show as boxes until it is installed. Install the package with: {comando} and restart the panel."),
    ("fuente_cjk_windows", "The selector and the 简体中文 / 日本語 languages will show as boxes until it is installed. On Windows: Settings → Time & language → Language & region → Add a language: Chinese (Simplified) or Japanese, with its language pack, and restart the panel."),
    ("fuente_cjk_generico", "The selector and the 简体中文 / 日本語 languages will show as boxes until it is installed. Install a system CJK font (Arch/CachyOS: noto-fonts-cjk; Debian/Ubuntu: fonts-noto-cjk) and restart the panel."),
    ("resultado_ok", "ok"),
    ("resultado_pausada", "paused by the owner"),
    ("resultado_reanudada", "resumed by the owner"),
    ("resultado_reactivada", "re-enabled by the owner"),
    ("resultado_total_apagado", "full control turned off by the owner"),
    ("resultado_total_activado", "full control turned on by the owner"),
    ("resultado_admin_apagado", "administrator turned off by the owner"),
    ("resultado_admin_activado", "administrator turned on by the owner"),
    ("resultado_admin_no_concedido", "administrator not granted: {motivo}"),
    ("resultado_monitor_elegido", "work monitor chosen by the owner"),
    ("resultado_mano_visible", "hand visible"),
    ("resultado_ojos_activados", "eyes turned on"),
    ("resultado_panico", "panic: disabled"),
    ("resultado_sesion_cerrada", "trust session ended by the owner"),
    ("resultado_cancelado", "cancelled by the owner"),
    ("resultado_bloqueado", "blocked"),
    ("resultado_destructivo_cancelado", "destructive command cancelled"),
    ("resultado_modo_activado", "mode turned on by the owner"),
    ("resultado_modo_apagado", "mode turned off by the owner"),
    ("resultado_activacion_cancelada", "activation cancelled"),
    ("dato_pidiendo_permiso", "asking the owner for permission"),
    ("dato_moviendo_mano", "moving the AI hand"),
    ("dato_clic", "AI click"),
    ("dato_escribiendo", "typing"),
    ("dato_arbol", "element tree"),
    ("dato_monitor", "monitor {nombre}"),
    ("dato_ventana", "window \"{nombre}\""),
    ("dato_abriendo", "opening {nombre}"),
];

/// Chino simplificado (zh-CN).
pub const ZH: &[(&str, &str)] = &[
    ("titulo_panel", "ManoSegura — 所有者面板"),
    ("titulo_overlay", "ManoSegura — AI 的手"),
    ("lema", "一个窗口。一台显示器。由你授权。更省 Token。"),
    ("pie_local", "一切都在你的电脑上运行：无云端、无账号。如需密码，由你在系统提示中输入。"),
    ("idioma_etiqueta", "语言"),
    ("estado_activa", "已启用"),
    ("estado_pausa", "已暂停"),
    ("estado_espera", "等待授权"),
    ("estado_desactivada", "已停用"),
    ("estado_inactiva", "未启用"),
    ("chip_control_total", "完全控制"),
    ("chip_confinado", "仅限一个窗口和一台显示器"),
    ("chip_administrador", "管理员"),
    ("chip_sin_admin", "无管理员权限"),
    ("sesion", "会话"),
    ("permiso_por_accion", "每次操作需授权"),
    ("nivel_maximo", "最高权限级别"),
    ("monitor_titulo", "工作显示器"),
    ("sin_lectura", "无读取结果"),
    ("sin_monitores", "此电脑未检测到显示器。"),
    ("principal_sufijo", " · 主显示器"),
    ("otro_monitor_libre", "另一台显示器仍可供你自由使用。"),
    ("ventana_titulo", "已授权窗口"),
    ("sin_ventana", "尚未选择窗口"),
    ("ia_pedira_permiso_ventana", "AI 在聚焦该窗口前会先征得你的许可。"),
    ("control_total_fuera", "完全控制已启用：AI 可以在此窗口之外操作。"),
    ("solo_esta_ventana", "只有此窗口会接收操作。"),
    ("zona_autorizada", "已授权区域"),
    ("ventana_autorizada", "已授权窗口"),
    ("nivel_sesion_titulo", "权限级别与会话"),
    ("sesion_titulo", "{nivel}会话"),
    ("sesion_caduca_info", "在到期前，此权限级别的操作无需再次授权。"),
    ("sin_sesion_info", "未开启信任会话：AI 会在每次操作前询问。"),
    ("nivel_maximo_linea", "最高权限级别：{nivel}"),
    ("solo_lectura_sufijo", " · 只读"),
    ("nivel_ver", "查看"),
    ("nivel_control", "控制"),
    ("nivel_consola", "控制台"),
    ("mano_ojos_titulo", "AI 的手与眼睛"),
    ("mano_guante", "戴手套的手"),
    ("ojos", "眼睛"),
    ("gesto_actual", "手势：{gesto}"),
    ("mirando_linea", "正在查看：{valor}"),
    ("nada_ahora", "暂无"),
    ("ultima_accion_linea", "上次操作：{valor} · ({x}, {y})"),
    ("ahorro_titulo", "TOKEN 节省量"),
    ("ahorrados", "已节省"),
    ("ahorro_frente", "与每次发送完整截图相比"),
    ("capturas_chip", "{n} 次截图"),
    ("eco_linea", "eco · mini · zoom · 无变化"),
    ("lo_que_ve_titulo", "AI 看到的内容"),
    ("escena_ultima", "场景 · 已记录的最近一次截图"),
    ("vista_previa_sin_captura", "预览 · 尚无真实截图"),
    ("mano_oculta", "手已隐藏"),
    ("ojos_desactivados", "眼睛已关闭"),
    ("control_total", "完全控制"),
    ("control_total_desc", "AI 将可以在整台电脑上操作，而不仅限于已授权的窗口和显示器。"),
    ("administrador", "管理员"),
    ("administrador_desc", "AI 将可以请求管理员权限。密码由你在系统提示中输入；ManoSegura 永远看不到。"),
    ("activo_caduca", "已启用 · {tiempo} 后到期"),
    ("apagado_se_activa", "已关闭 · 经你确认后启用 {minutos} 分钟"),
    ("reanudar", "继续"),
    ("pausar", "暂停"),
    ("panico_boton", "紧急停止"),
    ("cerrar_sesion_boton", "结束会话"),
    ("reactivar", "重新启用"),
    ("registro_titulo", "最近活动"),
    ("registro_vacio", "尚无活动记录。"),
    ("registro_total", "完全控制"),
    ("registro_admin", "管理员"),
    ("ahora", "刚刚"),
    ("hace_min", "{n} 分钟前"),
    ("hace_horas", "{n} 小时前"),
    ("hace_dias", "{n} 天前"),
    ("panico_titulo", "紧急停止？"),
    ("panico_cuerpo", "ManoSegura 将立即停用：会话、完全控制和管理员权限都会被取消。你可以随时重新启用。"),
    ("si_desactivar", "是，停用"),
    ("total_titulo", "启用完全控制？"),
    ("total_cuerpo", "AI 将可以在整台电脑上操作，超出已授权的窗口和显示器范围，直到到期或你将其关闭。"),
    ("admin_titulo", "启用管理员权限？"),
    ("admin_cuerpo", "AI 将可以请求管理员权限，直到到期或你将其关闭。密码由你在系统提示中输入；ManoSegura 永远看不到，也不会保存。"),
    ("si_activar", "是，启用"),
    ("cerrar_sesion_titulo", "结束信任会话？"),
    ("cerrar_sesion_cuerpo", "AI 将重新在每次操作前征得你的许可。"),
    ("si_cerrar", "是，结束"),
    ("caducara_en", "将在 {minutos} 分钟后到期"),
    ("cancelar", "取消"),
    ("gesto_abierta", "张开的手"),
    ("gesto_abierta_desc", "在已授权窗口内移动，不触碰任何内容。"),
    ("gesto_senalar", "指向"),
    ("gesto_senalar_desc", "在操作前指向即将使用的元素。"),
    ("gesto_pellizco", "捏合"),
    ("gesto_pellizco_desc", "点击它正在注视的位置。"),
    ("gesto_agarrar", "抓取"),
    ("gesto_agarrar_desc", "将元素从一处拖到另一处。"),
    ("gesto_rueda", "滚轮"),
    ("gesto_rueda_desc", "用鼠标滚轮滚动内容。"),
    ("gesto_teclado", "键盘"),
    ("gesto_teclado_desc", "输入文本或按下组合键。"),
    ("gesto_mirar", "查看"),
    ("gesto_mirar_desc", "读取屏幕：截图、元素树或状态。"),
    ("gesto_espera", "等待中"),
    ("gesto_espera_desc", "举手等待：等你授权后继续。"),
    ("gesto_oculta", "已隐藏"),
    ("gesto_oculta_desc", "手不会显示在屏幕上。"),
    ("gestos_titulo_sufijo", "  ·  手势"),
    ("gestos_subtitulo", "戴手套、长着眼睛的手会从上方跟随操作位置，不遮挡它，也不触碰你的鼠标。"),
    ("gestos_pie", "等待时，手会举起并直视你：在继续之前先征得你的许可。"),
    ("portada_chip", "AI 安全远程手 · SAFE AI HAND"),
    ("portada_descripcion", "你的 AI 助手只能在你允许的范围内查看和操作：一个已授权窗口、一台工作显示器，每次操作需授权或使用有期限的会话，配有紧急停止按钮，并记录它所做的一切。无云端、无账号：一切都在你的电脑上运行。"),
    ("rasgo_confinado_titulo", "真正受限"),
    ("rasgo_confinado_desc", "一个窗口、一台显示器；电脑的其余部分不在它的操作范围内。"),
    ("rasgo_permiso_titulo", "始终由你授权"),
    ("rasgo_permiso_desc", "每次操作需同意、会话有期限，完全控制和管理员权限只有在你启用时才生效。"),
    ("rasgo_tokens_titulo", "更省 Token"),
    ("rasgo_tokens_desc", "eco、mini 和 zoom 截图，屏幕未变化时返回“无变化”。"),
    ("portada_aceptar", "确定"),
    ("portada_pie", "一切都在你的电脑上 · 无云端 · 无账号 · Español / English / 简体中文 / 日本語"),
    ("fuente_cjk_titulo", "缺少包含中文和日文字符的字体"),
    ("fuente_cjk_linux", "在安装之前，语言选择器和简体中文 / 日本語会显示为方框。请用此命令安装软件包：{comando}，然后重启面板。"),
    ("fuente_cjk_windows", "在安装之前，语言选择器和简体中文 / 日本語会显示为方框。在 Windows 中：设置 → 时间和语言 → 语言和区域 → 添加语言：中文（简体）或日语，并安装其语言包，然后重启面板。"),
    ("fuente_cjk_generico", "在安装之前，语言选择器和简体中文 / 日本語会显示为方框。请安装系统 CJK 字体（Arch/CachyOS：noto-fonts-cjk；Debian/Ubuntu：fonts-noto-cjk），然后重启面板。"),
    ("resultado_ok", "ok"),
    ("resultado_pausada", "已被所有者暂停"),
    ("resultado_reanudada", "已被所有者继续"),
    ("resultado_reactivada", "已被所有者重新启用"),
    ("resultado_total_apagado", "完全控制已被所有者关闭"),
    ("resultado_total_activado", "完全控制已被所有者启用"),
    ("resultado_admin_apagado", "管理员权限已被所有者关闭"),
    ("resultado_admin_activado", "管理员权限已被所有者启用"),
    ("resultado_admin_no_concedido", "管理员权限未获批准：{motivo}"),
    ("resultado_monitor_elegido", "工作显示器已由所有者选择"),
    ("resultado_mano_visible", "手可见"),
    ("resultado_ojos_activados", "眼睛已启用"),
    ("resultado_panico", "紧急停止：已停用"),
    ("resultado_sesion_cerrada", "信任会话已被所有者结束"),
    ("resultado_cancelado", "已被所有者取消"),
    ("resultado_bloqueado", "已阻止"),
    ("resultado_destructivo_cancelado", "破坏性命令已取消"),
    ("resultado_modo_activado", "模式已被所有者启用"),
    ("resultado_modo_apagado", "模式已被所有者关闭"),
    ("resultado_activacion_cancelada", "启用已取消"),
    ("dato_pidiendo_permiso", "正在请求所有者授权"),
    ("dato_moviendo_mano", "正在移动 AI 的手"),
    ("dato_clic", "AI 点击"),
    ("dato_escribiendo", "正在输入"),
    ("dato_arbol", "元素树"),
    ("dato_monitor", "显示器 {nombre}"),
    ("dato_ventana", "窗口“{nombre}”"),
    ("dato_abriendo", "正在打开 {nombre}"),
];

/// Japonés (ja).
pub const JA: &[(&str, &str)] = &[
    ("titulo_panel", "ManoSegura — オーナーパネル"),
    ("titulo_overlay", "ManoSegura — AIの手"),
    ("lema", "ウィンドウは1つ。モニターは1台。許可はあなたが。トークンは節約。"),
    ("pie_local", "すべてあなたのPC上で完結します。クラウドもアカウントも不要です。パスワードが必要な場合は、システムのプロンプトであなた自身が入力します。"),
    ("idioma_etiqueta", "言語"),
    ("estado_activa", "有効中"),
    ("estado_pausa", "一時停止中"),
    ("estado_espera", "許可待ち"),
    ("estado_desactivada", "無効"),
    ("estado_inactiva", "停止中"),
    ("chip_control_total", "フルコントロール"),
    ("chip_confinado", "ウィンドウ1つとモニター1台に制限中"),
    ("chip_administrador", "管理者"),
    ("chip_sin_admin", "管理者権限なし"),
    ("sesion", "セッション"),
    ("permiso_por_accion", "操作ごとに許可"),
    ("nivel_maximo", "最大権限レベル"),
    ("monitor_titulo", "作業モニター"),
    ("sin_lectura", "読み取れません"),
    ("sin_monitores", "このPCではモニターを検出できませんでした。"),
    ("principal_sufijo", " · メイン"),
    ("otro_monitor_libre", "もう一方のモニターはあなたが自由に使えます。"),
    ("ventana_titulo", "許可されたウィンドウ"),
    ("sin_ventana", "ウィンドウ未選択"),
    ("ia_pedira_permiso_ventana", "AIはそのウィンドウにフォーカスする前に許可を求めます。"),
    ("control_total_fuera", "フルコントロール有効中：このウィンドウの外でも操作できます。"),
    ("solo_esta_ventana", "操作を受け取るのはこのウィンドウだけです。"),
    ("zona_autorizada", "許可エリア"),
    ("ventana_autorizada", "許可されたウィンドウ"),
    ("nivel_sesion_titulo", "権限レベルとセッション"),
    ("sesion_titulo", "{nivel}セッション"),
    ("sesion_caduca_info", "有効期限までは、このレベルの操作に許可は不要です。"),
    ("sin_sesion_info", "信頼セッションなし：AIは操作のたびに許可を求めます。"),
    ("nivel_maximo_linea", "最大権限レベル：{nivel}"),
    ("solo_lectura_sufijo", " · 読み取り専用"),
    ("nivel_ver", "閲覧"),
    ("nivel_control", "操作"),
    ("nivel_consola", "コンソール"),
    ("mano_ojos_titulo", "AIの手と目"),
    ("mano_guante", "手袋の手"),
    ("ojos", "目"),
    ("gesto_actual", "ジェスチャー：{gesto}"),
    ("mirando_linea", "見ているもの：{valor}"),
    ("nada_ahora", "今は何もありません"),
    ("ultima_accion_linea", "最後の操作：{valor} · ({x}, {y})"),
    ("ahorro_titulo", "トークン節約"),
    ("ahorrados", "節約済み"),
    ("ahorro_frente", "毎回フルスクリーンショットを送る場合と比べて"),
    ("capturas_chip", "スクリーンショット {n} 回"),
    ("eco_linea", "eco · mini · zoom · 変化なし"),
    ("lo_que_ve_titulo", "AIに見えているもの"),
    ("escena_ultima", "シーン · 記録済みの最新スクリーンショット"),
    ("vista_previa_sin_captura", "プレビュー · 実スクリーンショットはまだありません"),
    ("mano_oculta", "手は非表示"),
    ("ojos_desactivados", "目はオフ"),
    ("control_total", "フルコントロール"),
    ("control_total_desc", "AIは許可されたウィンドウとモニターだけでなく、PC全体で操作できるようになります。"),
    ("administrador", "管理者"),
    ("administrador_desc", "AIは管理者権限をリクエストできます。パスワードはシステム画面であなたが入力し、ManoSeguraは見ません。"),
    ("activo_caduca", "有効 · あと{tiempo}で期限切れ"),
    ("apagado_se_activa", "オフ · あなたの確認で{minutos}分間有効になります"),
    ("reanudar", "再開"),
    ("pausar", "一時停止"),
    ("panico_boton", "緊急停止"),
    ("cerrar_sesion_boton", "セッション終了"),
    ("reactivar", "再有効化"),
    ("registro_titulo", "最近のアクティビティ"),
    ("registro_vacio", "まだアクティビティの記録はありません。"),
    ("registro_total", "フルコントロール"),
    ("registro_admin", "管理者"),
    ("ahora", "たった今"),
    ("hace_min", "{n} 分前"),
    ("hace_horas", "{n} 時間前"),
    ("hace_dias", "{n} 日前"),
    ("panico_titulo", "緊急停止しますか？"),
    ("panico_cuerpo", "ManoSeguraはすぐに無効になります。セッション、フルコントロール、管理者はすべて取り消されます。いつでも再有効化できます。"),
    ("si_desactivar", "はい、無効にする"),
    ("total_titulo", "フルコントロールを有効にしますか？"),
    ("total_cuerpo", "AIは許可されたウィンドウとモニターの外を含め、PC全体で操作できるようになります。期限が切れるか、あなたがオフにするまで有効です。"),
    ("admin_titulo", "管理者を有効にしますか？"),
    ("admin_cuerpo", "AIは期限が切れるか、あなたがオフにするまで管理者権限をリクエストできます。パスワードはシステムのプロンプトであなたが入力し、ManoSeguraが見ることも保存することもありません。"),
    ("si_activar", "はい、有効にする"),
    ("cerrar_sesion_titulo", "信頼セッションを終了しますか？"),
    ("cerrar_sesion_cuerpo", "AIは再び操作のたびに許可を求めるようになります。"),
    ("si_cerrar", "はい、終了する"),
    ("caducara_en", "{minutos} 分後に期限切れになります"),
    ("cancelar", "キャンセル"),
    ("gesto_abierta", "開いた手"),
    ("gesto_abierta_desc", "許可されたウィンドウ内を、何にも触れずに移動します。"),
    ("gesto_senalar", "指さし"),
    ("gesto_senalar_desc", "操作する前に、使う要素を指さします。"),
    ("gesto_pellizco", "つまむ"),
    ("gesto_pellizco_desc", "見ている場所をクリックします。"),
    ("gesto_agarrar", "つかむ"),
    ("gesto_agarrar_desc", "要素をある場所から別の場所へドラッグします。"),
    ("gesto_rueda", "ホイール"),
    ("gesto_rueda_desc", "マウスホイールで内容をスクロールします。"),
    ("gesto_teclado", "キーボード"),
    ("gesto_teclado_desc", "テキストを入力したり、キーコンボを押したりします。"),
    ("gesto_mirar", "見る"),
    ("gesto_mirar_desc", "画面を読み取ります：スクリーンショット、要素ツリー、状態など。"),
    ("gesto_espera", "待機中"),
    ("gesto_espera_desc", "手を上げて、続けるためのあなたの許可を待っています。"),
    ("gesto_oculta", "非表示"),
    ("gesto_oculta_desc", "手は画面に表示されません。"),
    ("gestos_titulo_sufijo", "  ·  手のジェスチャー"),
    ("gestos_subtitulo", "目のある手袋の手が操作ポイントを上から追いかけ、隠すことも、あなたのマウスに触れることもありません。"),
    ("gestos_pie", "待機中は手が上がって正面を見ます。続ける前にあなたの許可を求めます。"),
    ("portada_chip", "AIのための安全なリモートハンド · SAFE AI HAND"),
    ("portada_descripcion", "あなたのAIアシスタントが見て操作できるのは、あなたが許可した場所だけです。許可されたウィンドウ1つと作業モニター1台、操作ごとの許可または期限付きセッション、緊急停止ボタン、そしてすべての操作の記録。クラウドもアカウントもなく、すべてあなたのPC上で完結します。"),
    ("rasgo_confinado_titulo", "しっかり制限"),
    ("rasgo_confinado_desc", "ウィンドウ1つとモニター1台。PCの残りの部分には手が届きません。"),
    ("rasgo_permiso_titulo", "許可は常にあなたが"),
    ("rasgo_permiso_desc", "操作ごとの同意、期限付きセッション、フルコントロールと管理者はあなたが有効にした場合のみ。"),
    ("rasgo_tokens_titulo", "トークン節約"),
    ("rasgo_tokens_desc", "eco・mini・zoomスクリーンショットと、画面が動いていないときの「変化なし」。"),
    ("portada_aceptar", "OK"),
    ("portada_pie", "すべてあなたのPC上で完結 · クラウドなし · アカウントなし · Español / English / 简体中文 / 日本語"),
    ("fuente_cjk_titulo", "中国語と日本語の文字を含むフォントがありません"),
    ("fuente_cjk_linux", "インストールするまで、言語セレクターと简体中文 / 日本語は四角で表示されます。次のコマンドでパッケージをインストールし、パネルを再起動してください：{comando}"),
    ("fuente_cjk_windows", "インストールするまで、言語セレクターと简体中文 / 日本語は四角で表示されます。Windowsでは：設定 → 時刻と言語 → 言語と地域 → 言語を追加：中国語（簡体字）または日本語を、その言語パックとともにインストールし、パネルを再起動してください。"),
    ("fuente_cjk_generico", "インストールするまで、言語セレクターと简体中文 / 日本語は四角で表示されます。システムのCJKフォントをインストールして（Arch/CachyOS：noto-fonts-cjk、Debian/Ubuntu：fonts-noto-cjk）、パネルを再起動してください。"),
    ("resultado_ok", "ok"),
    ("resultado_pausada", "オーナーが一時停止"),
    ("resultado_reanudada", "オーナーが再開"),
    ("resultado_reactivada", "オーナーが再有効化"),
    ("resultado_total_apagado", "フルコントロールをオーナーがオフ"),
    ("resultado_total_activado", "フルコントロールをオーナーが有効化"),
    ("resultado_admin_apagado", "管理者をオーナーがオフ"),
    ("resultado_admin_activado", "管理者をオーナーが有効化"),
    ("resultado_admin_no_concedido", "管理者が許可されませんでした：{motivo}"),
    ("resultado_monitor_elegido", "作業モニターをオーナーが選択"),
    ("resultado_mano_visible", "手を表示"),
    ("resultado_ojos_activados", "目を有効化"),
    ("resultado_panico", "緊急停止：無効化"),
    ("resultado_sesion_cerrada", "信頼セッションをオーナーが終了"),
    ("resultado_cancelado", "オーナーがキャンセル"),
    ("resultado_bloqueado", "ブロック済み"),
    ("resultado_destructivo_cancelado", "破壊的コマンドをキャンセル"),
    ("resultado_modo_activado", "モードをオーナーが有効化"),
    ("resultado_modo_apagado", "モードをオーナーがオフ"),
    ("resultado_activacion_cancelada", "有効化をキャンセル"),
    ("dato_pidiendo_permiso", "オーナーに許可をリクエスト中"),
    ("dato_moviendo_mano", "AIの手を移動中"),
    ("dato_clic", "AIクリック"),
    ("dato_escribiendo", "入力中"),
    ("dato_arbol", "要素ツリー"),
    ("dato_monitor", "モニター {nombre}"),
    ("dato_ventana", "ウィンドウ「{nombre}」"),
    ("dato_abriendo", "{nombre} を開いています"),
];

// ---------------------------------------------------------------------------
// Fuente CJK del sistema
// ---------------------------------------------------------------------------

/// Una fuente CJK encontrada en el sistema y la cara a usar dentro del
/// fichero (los `.ttc` de Noto traen JP/KR/SC/TC/HK: cara 0 = JP, 2 = SC).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuenteCjk {
    pub ruta: PathBuf,
    pub indice: u32,
}

/// Cara preferida según idioma para un nombre de fichero: en los TTC de
/// Noto Sans/Serif CJK la cara 2 es chino simplificado y la 0 japonés;
/// en el resto de fuentes, la primera cara.
fn indice_para(nombre_fichero: &str, idioma: Idioma) -> u32 {
    let nombre = nombre_fichero.to_lowercase();
    if (nombre.contains("notosanscjk") || nombre.contains("notoserifcjk"))
        && nombre.ends_with(".ttc")
    {
        match idioma {
            Idioma::Ja => 0,
            _ => 2,
        }
    } else {
        0
    }
}

/// Puntuación de preferencia de un nombre de fichero como fuente CJK para
/// `idioma` (menor = mejor). `None` si no parece una fuente CJK.
fn puntuacion_fuente(nombre_fichero: &str, idioma: Idioma) -> Option<u32> {
    let nombre = nombre_fichero.to_lowercase().replace(['-', '_', ' '], "");
    let extension_ok = nombre.ends_with(".ttc")
        || nombre.ends_with(".ttf")
        || nombre.ends_with(".otf");
    if !extension_ok {
        return None;
    }
    // Las negritas y monoespaciadas solo como último recurso.
    let castigo = if nombre.contains("bold") || nombre.contains("mono") {
        40
    } else {
        0
    };
    let base = if nombre.contains("notosanscjk") {
        0
    } else if nombre.contains("sourcehansans") || nombre.contains("sourcehanserif") {
        // Source Han viene por región: SC para chino, JP para japonés.
        let region = match idioma {
            Idioma::Ja => "jp",
            _ => "sc",
        };
        if nombre.contains(region) {
            5
        } else {
            25
        }
    } else if nombre.contains("notosanssc") || nombre.contains("notosansjp") {
        let region = match idioma {
            Idioma::Ja => "notosansjp",
            _ => "notosanssc",
        };
        if nombre.contains(region) {
            5
        } else {
            25
        }
    } else if nombre.contains("wqy") || nombre.contains("wenquanyi") {
        10
    } else if nombre.contains("msyh") || nombre.contains("simhei") || nombre.contains("deng") {
        // Microsoft YaHei / SimHei / DengXian (Windows, chino).
        if idioma == Idioma::Ja {
            25
        } else {
            10
        }
    } else if nombre.contains("yugoth")
        || nombre.contains("msgothic")
        || nombre.contains("meiryo")
        || nombre.contains("yumin")
    {
        // Yu Gothic / MS Gothic / Meiryo / Yu Mincho (Windows, japonés).
        if idioma == Idioma::Ja {
            10
        } else {
            25
        }
    } else if nombre.contains("notoserifcjk") {
        30
    } else if nombre.contains("pingfang") || nombre.contains("hiragino") {
        15
    } else if nombre.contains("droidsansfallback")
        || nombre.contains("uming")
        || nombre.contains("ukai")
        || nombre.contains("hansans")
    {
        35
    } else {
        return None;
    };
    Some(base + castigo)
}

/// Rutas habituales concretas, en orden de preferencia según idioma.
fn rutas_habituales(idioma: Idioma) -> Vec<PathBuf> {
    let mut rutas: Vec<PathBuf> = Vec::new();
    // Linux: Arch/CachyOS (noto-fonts-cjk), Debian/Ubuntu (fonts-noto-cjk),
    // Fedora y genéricas.
    for ruta in [
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/local/share/fonts/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
        "/usr/share/fonts/opentype/source-han-sans/SourceHanSansSC-Regular.otf",
        "/usr/share/fonts/opentype/source-han-sans/SourceHanSansJP-Regular.otf",
    ] {
        rutas.push(PathBuf::from(ruta));
    }
    // Windows: carpeta de fuentes del sistema (%WINDIR%\Fonts).
    let dir_windows = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
    let windows_zh = ["msyh.ttc", "msyhbd.ttc", "simhei.ttf", "Deng.ttf", "simsun.ttc"];
    let windows_ja = ["YuGothM.ttc", "YuGothR.ttc", "msgothic.ttc", "meiryo.ttc", "YuMincho.ttc"];
    let (primero, segundo) = if idioma == Idioma::Ja {
        (&windows_ja[..], &windows_zh[..])
    } else {
        (&windows_zh[..], &windows_ja[..])
    };
    for nombre in primero.iter().chain(segundo.iter()) {
        rutas.push(dir_windows.join(nombre));
    }
    // macOS, por si acaso (PingFang / Hiragino ya vienen con el sistema).
    for ruta in [
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
    ] {
        rutas.push(PathBuf::from(ruta));
    }
    rutas
}

/// Recorre un directorio de fuentes (profundidad limitada) recogiendo
/// ficheros que parezcan CJK.
fn recoger_fuentes(dir: &Path, profundidad: usize, salida: &mut Vec<PathBuf>) {
    if profundidad == 0 {
        return;
    }
    let Ok(entradas) = std::fs::read_dir(dir) else {
        return;
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            recoger_fuentes(&ruta, profundidad - 1, salida);
        } else if let Some(nombre) = ruta.file_name().and_then(|n| n.to_str()) {
            if puntuacion_fuente(nombre, Idioma::Zh).is_some()
                || puntuacion_fuente(nombre, Idioma::Ja).is_some()
            {
                salida.push(ruta);
            }
        }
    }
}

/// Candidatas CJK del sistema para `idioma`, de mejor a peor: primero las
/// rutas habituales que existan y luego lo encontrado recorriendo los
/// directorios de fuentes. Sin duplicados.
pub fn candidatas_fuente_cjk(idioma: Idioma) -> Vec<FuenteCjk> {
    let mut encontradas: Vec<PathBuf> = rutas_habituales(idioma)
        .into_iter()
        .filter(|r| r.is_file())
        .collect();

    let mut directorios: Vec<PathBuf> = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        directorios.push(PathBuf::from(&home).join(".local/share/fonts"));
        directorios.push(PathBuf::from(&home).join(".fonts"));
    }
    if let Some(windir) = std::env::var_os("WINDIR") {
        directorios.push(PathBuf::from(windir).join("Fonts"));
    }
    let mut escaneadas: Vec<PathBuf> = Vec::new();
    for dir in &directorios {
        recoger_fuentes(dir, 4, &mut escaneadas);
    }
    escaneadas.sort_by_key(|ruta| {
        let nombre = ruta
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        (
            puntuacion_fuente(nombre, idioma).unwrap_or(u32::MAX),
            ruta.clone(),
        )
    });
    for ruta in escaneadas {
        if !encontradas.contains(&ruta) {
            encontradas.push(ruta);
        }
    }

    encontradas
        .into_iter()
        .map(|ruta| {
            let indice = ruta
                .file_name()
                .and_then(|n| n.to_str())
                .map(|nombre| indice_para(nombre, idioma))
                .unwrap_or(0);
            FuenteCjk { ruta, indice }
        })
        .collect()
}

/// La mejor fuente CJK del sistema para `idioma`, si hay alguna.
pub fn buscar_fuente_cjk(idioma: Idioma) -> Option<FuenteCjk> {
    candidatas_fuente_cjk(idioma).into_iter().next()
}

/// ¿Hay fuente CJK en este equipo? (Para el aviso del panel sin cargar
/// todavía los bytes de la fuente.)
pub fn hay_fuente_cjk() -> bool {
    buscar_fuente_cjk(Idioma::Zh).is_some()
}

/// Valida la cabecera de una fuente y ajusta el índice de cara: egui
/// entra en pánico si la fuente no parsea, así que aquí se descarta lo
/// que no sea sfnt/TTC y se acota el índice a las caras que trae el TTC.
fn indice_valido(bytes: &[u8], indice: u32) -> Option<u32> {
    if bytes.len() < 12 {
        return None;
    }
    let etiqueta = &bytes[0..4];
    if etiqueta == b"ttcf" {
        let caras = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if caras == 0 {
            return None;
        }
        Some(indice.min(caras - 1))
    } else if etiqueta == [0x00, 0x01, 0x00, 0x00]
        || etiqueta == b"OTTO"
        || etiqueta == b"true"
        || etiqueta == b"typ1"
    {
        Some(0)
    } else {
        None
    }
}

/// Carga en egui la fuente CJK del sistema como reserva (tras la fuente
/// latina por defecto) de las familias proporcional y monoespaciada, con
/// la cara preferida para `idioma` (SC en chino, JP en japonés).
///
/// Devuelve `true` si quedó instalada. Es idempotente por idioma dentro
/// del mismo contexto: llamarlo en cada fotograma no relee el fichero ni
/// reescanea los directorios de fuentes; al cambiar de idioma se recarga
/// solo si cambia la cara preferida. Nunca incrusta fuentes: lee la del
/// sistema en tiempo de ejecución.
pub fn instalar_fuente_cjk(ctx: &egui::Context, idioma: Idioma) -> bool {
    let id_cache = Id::new("manosegura_fuente_cjk");
    if let Some((idioma_cache, ok)) =
        ctx.data_mut(|d| d.get_temp::<(Idioma, bool)>(id_cache))
    {
        if idioma_cache == idioma {
            return ok;
        }
    }

    let mut instalada = false;
    for candidata in candidatas_fuente_cjk(idioma) {
        let Ok(bytes) = std::fs::read(&candidata.ruta) else {
            continue;
        };
        let Some(indice) = indice_valido(&bytes, candidata.indice) else {
            continue;
        };
        let mut fuentes = FontDefinitions::default();
        let mut datos = FontData::from_owned(bytes);
        datos.index = indice;
        fuentes
            .font_data
            .insert("manosegura-cjk".to_owned(), datos);
        for familia in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(lista) = fuentes.families.get_mut(&familia) {
                lista.push("manosegura-cjk".to_owned());
            }
        }
        ctx.set_fonts(fuentes);
        instalada = true;
        break;
    }

    ctx.data_mut(|d| d.insert_temp(id_cache, (idioma, instalada)));
    instalada
}

/// Comando de instalación del paquete CJK según el contenido de
/// `/etc/os-release`. `None` si la distro no se reconoce.
fn comando_para_os_release(contenido: &str) -> Option<&'static str> {
    let mut id = String::new();
    let mut id_like = String::new();
    for linea in contenido.lines() {
        if let Some(valor) = linea.strip_prefix("ID=") {
            id = valor.trim().trim_matches('"').to_lowercase();
        } else if let Some(valor) = linea.strip_prefix("ID_LIKE=") {
            id_like = valor.trim().trim_matches('"').to_lowercase();
        }
    }
    let familia = format!("{id} {id_like}");
    let es = |nombres: &[&str]| {
        familia
            .split_whitespace()
            .any(|parte| nombres.contains(&parte))
    };
    if es(&["arch", "cachyos", "manjaro", "endeavouros", "garuda", "artix"]) {
        Some("sudo pacman -S noto-fonts-cjk")
    } else if es(&["debian", "ubuntu", "linuxmint", "pop", "elementary", "raspbian"]) {
        Some("sudo apt install fonts-noto-cjk")
    } else if es(&["fedora", "rhel", "centos", "rocky", "almalinux"]) {
        Some("sudo dnf install google-noto-sans-cjk-fonts")
    } else if es(&["opensuse", "suse", "sles"]) {
        Some("sudo zypper install noto-sans-sc-fonts noto-sans-jp-fonts")
    } else if es(&["void"]) {
        Some("sudo xbps-install -S noto-fonts-cjk")
    } else if es(&["alpine"]) {
        Some("sudo apk add font-noto-cjk")
    } else {
        None
    }
}

/// Comando de instalación en este equipo, si es Linux y se reconoce la
/// distro. En Windows/macOS no hay comando: el aviso da los pasos.
pub fn comando_instalar_cjk() -> Option<&'static str> {
    if cfg!(windows) || cfg!(target_os = "macos") {
        return None;
    }
    let contenido = std::fs::read_to_string("/etc/os-release").ok()?;
    comando_para_os_release(&contenido)
}

/// Aviso claro para el panel cuando falta la fuente CJK, en `idioma` y
/// con el paquete/comando que toca en este sistema. Devuelve
/// `(título, cuerpo)`.
pub fn aviso_fuente_cjk(idioma: Idioma) -> (String, String) {
    let titulo = texto(idioma, "fuente_cjk_titulo").to_string();
    let cuerpo = if cfg!(windows) {
        texto(idioma, "fuente_cjk_windows").to_string()
    } else if let Some(comando) = comando_instalar_cjk() {
        texto(idioma, "fuente_cjk_linux").replace("{comando}", comando)
    } else {
        texto(idioma, "fuente_cjk_generico").to_string()
    };
    (titulo, cuerpo)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn claves(tabla: &'static [(&'static str, &'static str)]) -> BTreeSet<&'static str> {
        tabla.iter().map(|(k, _)| *k).collect()
    }

    #[test]
    fn tablas_mismas_claves_sin_duplicados_ni_vacios() {
        let referencia = claves(ES);
        assert_eq!(referencia.len(), ES.len(), "claves duplicadas en ES");
        for (nombre, tabla) in [("EN", EN), ("ZH", ZH), ("JA", JA)] {
            assert_eq!(
                claves(tabla),
                referencia,
                "la tabla {nombre} no tiene exactamente las mismas claves que ES"
            );
            assert_eq!(tabla.len(), ES.len(), "la tabla {nombre} difiere en tamaño");
            // Mismo orden, para que revisar traducciones sea comparar filas.
            let orden: Vec<&str> = tabla.iter().map(|(k, _)| *k).collect();
            let orden_es: Vec<&str> = ES.iter().map(|(k, _)| *k).collect();
            assert_eq!(orden, orden_es, "la tabla {nombre} no sigue el orden de ES");
        }
        for (nombre, tabla) in [("ES", ES), ("EN", EN), ("ZH", ZH), ("JA", JA)] {
            for (clave, valor) in tabla {
                assert!(
                    !valor.trim().is_empty(),
                    "{nombre}.{clave} está vacía"
                );
            }
        }
        assert!(ES.len() > 100, "se esperaban todas las cadenas del panel");
    }

    #[test]
    fn marcadores_coinciden_entre_idiomas() {
        // {nivel}, {minutos}… deben estar en las cuatro versiones o el
        // replace del panel dejaría el marcador a la vista en algún idioma.
        let marcadores = |valor: &str| -> BTreeSet<String> {
            let mut salida = BTreeSet::new();
            let mut resto = valor;
            while let Some(inicio) = resto.find('{') {
                resto = &resto[inicio + 1..];
                if let Some(fin) = resto.find('}') {
                    salida.insert(resto[..fin].to_string());
                    resto = &resto[fin + 1..];
                } else {
                    break;
                }
            }
            salida
        };
        for (clave, valor_es) in ES {
            let esperado = marcadores(valor_es);
            for idioma in Idioma::TODOS {
                assert_eq!(
                    marcadores(texto(idioma, clave)),
                    esperado,
                    "marcadores distintos en {clave} ({idioma:?})"
                );
            }
        }
    }

    #[test]
    fn texto_y_respaldo() {
        assert_eq!(texto(Idioma::Es, "pausar"), "Pausar");
        assert_eq!(texto(Idioma::En, "pausar"), "Pause");
        assert_eq!(texto(Idioma::Zh, "pausar"), "暂停");
        assert_eq!(texto(Idioma::Ja, "pausar"), "一時停止");
        // Clave desconocida: se devuelve la clave, nunca un blanco.
        assert_eq!(texto(Idioma::Zh, "clave_que_no_existe"), "clave_que_no_existe");
        // Nombres propios y comandos sin traducir.
        for idioma in Idioma::TODOS {
            assert!(texto(idioma, "titulo_panel").starts_with("ManoSegura"));
            assert!(texto(idioma, "eco_linea").starts_with("eco · mini · zoom"));
        }
    }

    #[test]
    fn chino_y_japones_son_cjk_de_verdad() {
        let es_cjk = |s: &str| {
            s.chars().any(|c| {
                ('\u{4e00}'..='\u{9fff}').contains(&c)
                    || ('\u{3040}'..='\u{30ff}').contains(&c)
            })
        };
        for clave in ["lema", "pausar", "panico_boton", "registro_titulo", "cancelar"] {
            assert!(es_cjk(texto(Idioma::Zh, clave)), "ZH.{clave} sin CJK");
            assert!(es_cjk(texto(Idioma::Ja, clave)), "JA.{clave} sin CJK");
        }
        assert_eq!(Idioma::Zh.nombre_nativo(), "简体中文");
        assert_eq!(Idioma::Ja.nombre_nativo(), "日本語");
        assert_eq!(Idioma::Es.nombre_nativo(), "Español");
        assert_eq!(Idioma::En.nombre_nativo(), "English");
    }

    #[test]
    fn codigos_y_migracion() {
        assert_eq!(Idioma::default(), Idioma::Es);
        assert_eq!(Idioma::Es.codigo(), "es-ES");
        assert_eq!(Idioma::Zh.codigo(), "zh-CN");
        for idioma in Idioma::TODOS {
            assert_eq!(Idioma::desde_codigo(idioma.codigo()), Some(idioma));
        }
        assert_eq!(Idioma::desde_codigo(" ES_es "), Some(Idioma::Es));
        assert_eq!(Idioma::desde_codigo("en-US"), Some(Idioma::En));
        assert_eq!(Idioma::desde_codigo("zh_Hans"), Some(Idioma::Zh));
        assert_eq!(Idioma::desde_codigo("ja-JP"), Some(Idioma::Ja));
        assert_eq!(Idioma::desde_codigo("简体中文"), Some(Idioma::Zh));
        assert_eq!(Idioma::desde_codigo("日本語"), Some(Idioma::Ja));
        assert_eq!(Idioma::desde_codigo("fr"), None);
        assert_eq!(Idioma::desde_codigo(""), None);
        assert_eq!(Idioma::desde_idioma_en(true), Idioma::En);
        assert_eq!(Idioma::desde_idioma_en(false), Idioma::Es);
    }

    #[test]
    fn gestos_en_los_cuatro_idiomas() {
        let gestos = [
            Gesto::Abierta,
            Gesto::Senalar,
            Gesto::Pellizco,
            Gesto::Agarrar,
            Gesto::Rueda,
            Gesto::Teclado,
            Gesto::Mirar,
            Gesto::Espera,
            Gesto::Oculta,
        ];
        for gesto in gestos {
            for idioma in Idioma::TODOS {
                assert!(!nombre_gesto(idioma, gesto).is_empty());
                assert!(!descripcion_gesto(idioma, gesto).is_empty());
            }
        }
        assert_eq!(nombre_gesto(Idioma::Zh, Gesto::Espera), "等待中");
        assert_eq!(nombre_gesto(Idioma::Ja, Gesto::Espera), "待機中");
    }

    #[test]
    fn datos_conocidos_se_traducen_y_el_resto_pasa() {
        assert_eq!(
            traducir_dato_conocido(Idioma::Zh, "pausada por el dueño"),
            "已被所有者暂停"
        );
        assert_eq!(
            traducir_dato_conocido(Idioma::Ja, "administrador no concedido: sin polkit"),
            "管理者が許可されませんでした：sin polkit"
        );
        assert_eq!(
            traducir_dato_conocido(Idioma::En, "ventana «Bloc de notas»"),
            "window \"Bloc de notas\""
        );
        // Datos desconocidos (títulos, comandos) intactos.
        assert_eq!(
            traducir_dato_conocido(Idioma::Zh, "click-eco"),
            "click-eco"
        );
        assert_eq!(
            traducir_dato_conocido(Idioma::Ja, "Mi ventana rara"),
            "Mi ventana rara"
        );
    }

    #[test]
    fn comando_segun_distro() {
        assert_eq!(
            comando_para_os_release("ID=cachyos\nID_LIKE=arch\n"),
            Some("sudo pacman -S noto-fonts-cjk")
        );
        assert_eq!(
            comando_para_os_release("ID=arch\n"),
            Some("sudo pacman -S noto-fonts-cjk")
        );
        assert_eq!(
            comando_para_os_release("ID=ubuntu\nID_LIKE=debian\n"),
            Some("sudo apt install fonts-noto-cjk")
        );
        assert_eq!(
            comando_para_os_release("ID=\"debian\"\n"),
            Some("sudo apt install fonts-noto-cjk")
        );
        assert_eq!(
            comando_para_os_release("ID=fedora\n"),
            Some("sudo dnf install google-noto-sans-cjk-fonts")
        );
        assert_eq!(comando_para_os_release("ID=plan9\n"), None);
        assert_eq!(comando_para_os_release(""), None);
    }

    #[test]
    fn indice_y_puntuacion_de_fuentes() {
        assert_eq!(indice_para("NotoSansCJK-Regular.ttc", Idioma::Zh), 2);
        assert_eq!(indice_para("NotoSansCJK-Regular.ttc", Idioma::Ja), 0);
        assert_eq!(indice_para("NotoSansCJK-Regular.ttc", Idioma::Es), 2);
        assert_eq!(indice_para("msyh.ttc", Idioma::Zh), 0);
        assert_eq!(indice_para("YuGothM.ttc", Idioma::Ja), 0);

        assert!(puntuacion_fuente("NotoSansCJK-Regular.ttc", Idioma::Zh).is_some());
        assert!(puntuacion_fuente("wqy-microhei.ttc", Idioma::Zh).is_some());
        assert!(puntuacion_fuente("msyh.ttc", Idioma::Zh).is_some());
        assert!(puntuacion_fuente("YuGothM.ttc", Idioma::Ja).is_some());
        assert!(puntuacion_fuente("msgothic.ttc", Idioma::Ja).is_some());
        assert_eq!(puntuacion_fuente("DejaVuSans.ttf", Idioma::Zh), None);
        assert_eq!(puntuacion_fuente("NotoSansCJK-Regular.txt", Idioma::Zh), None);
        // La regular gana a la negrita; la región propia gana a la ajena.
        assert!(
            puntuacion_fuente("NotoSansCJK-Regular.ttc", Idioma::Zh)
                < puntuacion_fuente("NotoSansCJK-Bold.ttc", Idioma::Zh)
        );
        assert!(
            puntuacion_fuente("SourceHanSansSC-Regular.otf", Idioma::Zh)
                < puntuacion_fuente("SourceHanSansJP-Regular.otf", Idioma::Zh)
        );
        assert!(
            puntuacion_fuente("SourceHanSansJP-Regular.otf", Idioma::Ja)
                < puntuacion_fuente("SourceHanSansSC-Regular.otf", Idioma::Ja)
        );
    }

    #[test]
    fn cabecera_fuente_validada() {
        // TTC con 10 caras: el índice se acota, no se sale.
        let mut ttc = b"ttcf".to_vec();
        ttc.extend_from_slice(&[0, 1, 0, 0]);
        ttc.extend_from_slice(&10u32.to_be_bytes());
        assert_eq!(indice_valido(&ttc, 2), Some(2));
        assert_eq!(indice_valido(&ttc, 99), Some(9));
        // TTF/OTF sueltos: cara 0.
        let mut ttf = vec![0x00, 0x01, 0x00, 0x00];
        ttf.extend_from_slice(&[0; 8]);
        assert_eq!(indice_valido(&ttf, 3), Some(0));
        // Basura o fichero corto: se descarta (egui entraría en pánico).
        assert_eq!(indice_valido(b"esto no es una fuente", 0), None);
        assert_eq!(indice_valido(b"ttcf", 0), None);
    }

    #[test]
    fn aviso_fuente_cjk_con_paquete() {
        for idioma in Idioma::TODOS {
            let (titulo, cuerpo) = aviso_fuente_cjk(idioma);
            assert!(!titulo.is_empty());
            assert!(!cuerpo.is_empty());
            // El aviso nombra los idiomas afectados tal como se ven en el
            // selector, en cualquier idioma del panel.
            assert!(cuerpo.contains("简体中文"), "{idioma:?}: {cuerpo}");
            assert!(cuerpo.contains("日本語"), "{idioma:?}: {cuerpo}");
            assert!(!cuerpo.contains("{comando}"), "marcador sin rellenar");
        }
    }
}
