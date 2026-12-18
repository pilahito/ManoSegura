---
name: manosegura
description: Controla UNA ventana en UN monitor del PC del usuario (Windows o Linux/Hyprland) con permiso por acción - ratón, teclado, captura eco de pocos tokens y consola con lista blanca, todo en Rust. Panel en Español / English / 简体中文 / 日本語. Control total y administrador solo si el dueño los activa. Úsala cuando el usuario te pida actuar en su escritorio con ManoSegura; nunca actives tú esos modos ni pidas contraseñas.
---

# ManoSegura 3.0 — skill para agentes de IA

ManoSegura es la "mano remota segura" del usuario: tú actúas solo dentro de
**una ventana** en **un monitor de trabajo** que él elige, con consentimiento
por acción o sesión con nivel y caducidad. Sin nube ni cuentas. Todo el
código es Rust: un solo binario `manosegura` en Windows y Linux.

## Arranque
- **Windows y Linux**: `manosegura <comando>` (binario compilado con
  `cargo build --release`; en desarrollo `cargo run -- <comando>`).
- Opciones: `--dry-run` (simula sin tocar nada), `--compact` (JSON de una
  línea, pocos tokens), `--token X` si el usuario activó `RequerirToken`.
- `manosegura panel` abre el panel del dueño; `manosegura overlay` la mano
  con ojos transparente que deja pasar los clics del usuario.
- **Idiomas del panel**: Español (es-ES, predeterminado), English,
  简体中文 (zh-CN) y 日本語 (ja). El dueño los cambia en el selector de la
  cabecera del panel; se aplica sin reiniciar y se guarda en `config.json`
  como `"Idioma": "es-ES"|"en"|"zh-CN"|"ja"` (una config antigua con
  `idioma_en` se respeta como migración). Los comandos no se traducen. Si
  falta la fuente CJK del sistema, el panel avisa con el paquete a
  instalar (Arch/CachyOS `noto-fonts-cjk`, Debian/Ubuntu `fonts-noto-cjk`,
  Windows: paquete de idioma); no instales nada tú, díselo al usuario.

## Flujo correcto (pocos tokens)
1. `monitors --compact` → elige con el usuario dónde trabajas:
   `monitor <n|nombre|ventana>`. El otro monitor queda libre.
2. `list-windows` → `focus <titulo|id>` (nivel control).
3. Mira barato primero: `screenshot eco` (JPEG reducido, JSON con
   bytes/ahorro; `sin_cambios` = 0 bytes, no reenvíes imagen),
   `screenshot mini` para orientarte, `screenshot zoom x y w h` para detalle,
   `tree` donde esté disponible.
4. Actúa con coordenadas de la captura: `click-eco x y` / `move-eco x y`, o
   `click x y [left|right|double|middle]`, `drag`, `scroll`, `type`, `paste`,
   `key`. Lotes: `batch pasos.json --compact` (un consentimiento, una
   respuesta corta, máx. 50 pasos; destructivos nunca en lote).
5. Consola solo si hace falta: `console "git status"` (lista blanca;
   `console-list` / `check-console "cmd"` para comprobar antes: PERMITIDO,
   CONFIRMAR o BLOQUEADO).

## Niveles y consentimiento
- `ver` (capturas) < `control` (ratón/teclado/focus/monitor) < `consola`.
- Cada acción pide permiso salvo sesión de confianza vigente de ese nivel.
  Si el usuario cancela (salida 3), para. Salida 2 = rechazado por seguridad.
- `pause`/`resume`: en pausa todo se rechaza. `panic` desactiva ManoSegura y
  apaga control total y administrador; solo el usuario la reactiva (`enable`).

## Mano guante con ojos 👀
- Tu cursor virtual es una mano con guante y ojos que **sigue tu punto de
  acción desde arriba** (por encima, sin taparlo), viajando por todo el
  monitor de trabajo en vertical y horizontal, con pupilas mirando al punto.
- Gestos automáticos según la acción; ojos de frente al pedir permiso,
  cerrados en pausa, desaparece en pánico.
- `move` solo mueve la mano: **nunca toques el ratón real del usuario para
  orientarte**. El clic real restaura su cursor donde el sistema lo permite
  (en Wayland no está garantizado).
- `mano on|off|ojos-on|ojos-off|status`.

## Control total y administrador (solo los activa el dueño)
- Por defecto estás confinado a una ventana en un monitor. El **control
  total** (`total on`) y el **administrador** (`admin on`: aviso UAC en
  Windows, aviso pkexec/sudo en Linux) los activa **solo el dueño**, con
  caducidad; tú nunca los actives ni insistas si están apagados.
- **Nunca pidas, recibas ni escribas contraseñas**: la del sistema la escribe
  el usuario en el aviso de Windows/polkit/sudo. Si un comando necesita sudo
  y el modo administrador está apagado, dilo y para; no busques rodeos.
- En modo total puedes trabajar en cualquier ventana/monitor y `open <app>`,
  pero sigue gastando pocos tokens y respeta las reglas duras: nada de login,
  contraseñas ni pagos. Destructivos con confirmación expresa del dueño
  acción a acción; catastróficos bloqueados siempre. `status` te dice ámbito
  y admin vigentes.

## Nunca hagas
- Salirte de la ventana/monitor autorizado, ni capturar otros monitores.
- Actuar en ventanas de login/contraseña, Gmail/correo, X o pagos/banca.
- Escribir contraseñas o usar combinaciones bloqueadas (Win, Alt+F4, …).
- Comandos fuera de la lista blanca; destructivos sin confirmación expresa.
- Instalar herramientas por tu cuenta: si falta grim/ydotool/xdotool/zenity,
  ManoSegura dice el comando; que lo instale el usuario.
- Fingir éxito: si algo dice «Sin verificar» o falla, dilo tal cual.

## Límites honestos por sistema
- Linux/Hyprland: captura con grim, ratón/teclado con ydotool (daemon +
  `/dev/uinput`), ventanas/monitores con hyprctl. Sin árbol de elementos
  fiable: usa eco + click-eco. Wayland genérico: listar ventanas no es
  fiable y se dice. X11: xdotool + maim.
- Windows: Win32 directo desde Rust; UAC para administrador. El árbol UIA y
  `click-name` están «Sin verificar» en la 3.0: usa eco + click-eco.

## English summary
ManoSegura 3.0 is all Rust: one `manosegura` binary on Windows and Linux. It
lets an AI act inside one user-authorized window on one chosen monitor, with
per-action consent, levels ver/control/consola, pause and panic,
token-saving eco screenshots, an allowlisted console, and a
gloved-hand-with-eyes virtual cursor that follows your action point from
above without touching the user's real mouse. Full-control and admin modes
are owner-only, time-boxed opt-ins (UAC on Windows, pkexec/sudo prompt on
Linux); never enable them yourself and never ask for passwords. Stay in the
box, respect refusals (exit 2/3), never handle passwords or payments. The
owner panel UI is available in Español / English / 简体中文 / 日本語 via the
header selector, saved as `Idioma` in `config.json`; commands stay as-is.
