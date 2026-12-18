# ManoSegura 2.4 🖐️👀🔒

![Portada de ManoSegura 2.4 (vista previa del diseño)](vistas/portada-readme.jpg)

**Una ventana. Un monitor. Tu permiso. Pocos tokens. Dos ratones: el tuyo intacto y el de la IA con guante y ojos.** / **One window. One monitor. Your permission. Few tokens. Two mice: yours untouched, the AI's gloved with eyes.**

**ES** · Una "mano remota" segura para que un asistente de IA controle **una sola ventana** en **un monitor elegido** de Windows: ratón, teclado, captura de pantalla y consola autorizada, siempre con tu permiso.
**EN** · A safe "remote hand" that lets an AI assistant control **one window** on **one chosen monitor** in Windows: mouse, keyboard, screenshots and an authorized console — always with your permission.

Windows: PowerShell 5.1+. Linux: Python 3 + herramientas del sistema (grim/ydotool/hyprctl o xdotool/maim). Sin descargas de ManoSegura, sin nube ni cuentas. / No cloud, no accounts.

> **Estado / Status:** 2.4.0 sobre la 2.3 (control total y modo administrador opt-in del dueño: UAC en Windows, pkexec/sudo en Linux, siempre con caducidad). Lógica pura con tests en Windows (`tests\Test-Logica.ps1`, 94 tests) y Linux (`linux/tests/test_logica.py`, 56/56 en seco); el control real está **«Sin verificar en Windows»** y **«Sin verificar en Hyprland real»** hasta las pruebas exactas de abajo.

---

## Español

### Novedades 2.4: control total y administrador, solo si tú los activas
- **Modo control total** (`total on [minutos]` / interruptor 🌐 del panel, **apagado por defecto**, caducidad `TotalMinutos`, 30 min): con tu confirmación expresa, la IA puede trabajar en **cualquier ventana y monitor**, **abrir aplicaciones** (`open <aplicación>`) y usar consola amplia (lista blanca normal + `ConsolaPermitidosAdmin`). Sin él, sigue el confinamiento de siempre: una ventana en un monitor. La mano guante con ojos sigue mostrando dónde actúa; pausa y pánico cortan igual de rápido, y el pánico apaga también los modos.
- **Modo administrador en Windows** (`admin on [minutos]` / interruptor 🛡 del panel, caducidad `AdminMinutos`, 15 min): ManoSegura se relanza elevado y **Windows muestra su aviso UAC**; aceptas tú (y escribes tu contraseña solo si Windows la pide, en su aviso). Indicador «ADMINISTRADOR» en panel y cartel. Si rechazas el UAC, se queda en modo normal y queda registrado.
- **Administrador en Linux / sudo** (`admin on [minutos]` / interruptor 🛡): sale el **aviso gráfico de contraseña del sistema** (`pkexec`/polkit; en TitanOS/Hyprland con tu agente polkit habitual) o `sudo` en terminal. **La contraseña la escribes tú en el aviso del sistema: ManoSegura nunca la ve, ni la guarda, ni la pasa por argumentos ni por la IA.** Comandos con `sudo` solo dentro de este modo y con la lista blanca ampliada; sin pkexec/sudo, mensaje claro con qué instalar, sin instalar nada automáticamente.
- **Reglas que no se mueven ni en total ni en administrador**: nunca escribir contraseñas ni en campos de contraseña, nunca login ni pagos por la IA, y los comandos **destructivos piden tu confirmación expresa acción a acción** (sin sesión ni lotes); los catastróficos (format, mkfs, `rm -rf /`, diskpart…) están **bloqueados siempre**.
- **Auditoría reforzada**: cada acción registra hora, nivel, **ámbito** (ventana/total), **admin** sí/no y resultado en `logs/auditoria.jsonl`; el panel muestra el resumen y los interruptores con su estado.
- **Riesgos honestos**: en control total la IA ya no está confinada a una ventana, y en administrador sus comandos corren con privilegio del sistema. Por eso ambos modos nacen apagados, caducan solos, solo los activas tú y el pánico los corta. Actívalos solo mientras los necesites.

![Panel de ManoSegura 2.4 con interruptores de control total y administrador (vista previa del diseño)](vistas/panel-2.4-modos.jpg)

### Novedades 2.3: interfaz profesional
- **Sistema de diseño propio ManoSegura**: paleta oscura profesional con acento verde ManoSegura, tipografía del sistema con jerarquía clara, espaciados consistentes, tarjetas redondeadas con borde y sombra sutil (GDI+ en Windows, CSS GTK en Linux) y estados con color semántico: **verde** activa, **ámbar** pausa/espera, **rojo** pánico, **gris** inactiva. La paleta y los estados viven en la lógica pura (`Get-PaletaManoSegura` / `PALETA`, `Get-EstadoVisual` / `estado_visual`) con tests en ambos sistemas.
- **Panel del dueño reorganizado como producto**: cabecera con marca y pastilla de estado general, tarjetas de **Monitor de trabajo**, **Ventana autorizada**, **Nivel y sesión**, **Mano y ojos de la IA**, **Ahorro de tokens** y **Lo que ve la IA**, registro reciente con icono por tipo de acción, y botones grandes **Pausar/Reanudar**, **PÁNICO**, **Cerrar sesión** y **Reactivar**, con confirmación en pánico y cierre de sesión. Ventana redimensionable con mínimos sensatos, textos ES/EN y accesibilidad básica (contraste, botones grandes, foco de teclado).
- **Panel gráfico también en Linux** (`linux/panel_gtk.py`, GTK3): mismo diseño y tarjetas; sin PyGObject degrada al panel de terminal, sin fingir.
- **Mano guante y ojos redibujados**: formas suaves, sombra suave, puño con degradado e iris con brillo; gestos claros a tamaño pequeño. Misma idea: es el ratón de la IA, desde arriba, viajando por la pantalla sin tapar el punto, y tu ratón intacto.
- Sin cambios de comandos ni de seguridad: niveles, consentimiento, pausa, pánico, auditoría y capturas eco como en la 2.2.

![Panel de ManoSegura 2.3 (vista previa del diseño)](vistas/panel-manosegura.jpg)
![Mano guante con ojos y gestos 2.3 (vista previa del diseño)](vistas/mano-gestos.jpg)

### Novedades 2.2: la mano guante con ojos es el ratón de la IA, multimonitor, skill y Linux
- **Dos ratones en pantalla**: el tuyo, intacto, y **el de la IA: una mano con guante que se mueve** haciendo las acciones, con **ojos 👀 que miran al punto exacto** donde actúa. El conjunto **sigue el punto de acción desde arriba** (por encima, sin tapar el elemento), viajando con movimiento suave por todo el monitor de trabajo en vertical y horizontal, nunca fijo en el centro y sin salirse de ese monitor. Overlay transparente click-through, sin foco: tus clics pasan a través.
- **Gestos según la acción**: mano abierta al moverse, dedo señalando al apuntar, pellizco al hacer clic, mano agarrando al arrastrar, gesto de rueda al scroll, mano de teclado al escribir/consola, ojos bien abiertos al mirar/capturar, mano en alto y ojos de frente al pedirte consentimiento, ojos cerrados en pausa, y en pánico todo desaparece al instante. Parpadeo ocasional. Configurable: `ManoGuante`, `OjosIA`, `ManoTamano`, `ManoOpacidad`, y `mano on|off` / casilla en el panel.
- **Tu ratón no se toca**: `move` solo mueve la mano de la IA. Límite honesto: en Windows y X11 el clic real usa el cursor del sistema un instante y ManoSegura **lo devuelve a su sitio** tras cada clic/arrastre/scroll (`RestaurarRaton`); en Wayland el clic va por ydotool (dispositivo virtual) y el compositor no expone la posición de tu cursor, así que esa restauración no está garantizada.
- **Varias pantallas sin molestar**: `monitors [--compact]` lista pantallas y cuál es la de trabajo; `monitor <n|nombre|ventana>` (o el selector del panel) confina a la IA a ese monitor: capturas, mano, cartel y diálogos solo ahí, y **el otro monitor queda libre para ti**. Si mueves la ventana autorizada a otra pantalla, ManoSegura **pausa** y pide confirmación antes de seguir allí.
- **También una skill**: `skill/manosegura/SKILL.md` enseña a un agente de IA a usar ManoSegura (flujo de pocos tokens, niveles, mano/ojos, monitor, pánico, qué nunca hacer) en Windows y Linux, sin leerse todo este README.
- **Soporte Linux** (`linux/manosegura.py`, Python 3 stdlib + herramientas del sistema, sin dependencias pip): mismas capacidades y seguridad. TitanOS/Hyprland: `hyprctl` (ventanas/monitores), `grim` (captura), `ydotool` (ratón/teclado virtual), overlay GTK click-through (`linux/mano_overlay.py`). Otro Wayland: `wlr-randr` para monitores y honestidad donde listar ventanas no es fiable. X11: `xdotool` + `maim`. Si falta una herramienta, mensaje con el comando para Arch/CachyOS y Debian/Ubuntu; **nunca instala nada**. ydotool necesita su daemon y `/dev/uinput`: regla udev de ejemplo en `linux/99-manosegura-uinput.rules.example` para copiar tú, nunca escrita sin tu confirmación. Sin PyGObject no hay overlay fiable: degrada a indicador en `panel`/`status` («Mirando a: …»), sin fingir mano.
- Panel del dueño: selector de monitor de trabajo, casilla de mano guante e indicador «Mirando a: gesto … en (x,y)».

![Mano guante con ojos y gestos (vista previa del diseño)](vistas/mano-gestos.jpg)
![Selector de monitor de trabajo (vista previa del diseño)](vistas/selector-monitor.jpg)

### Novedades 2.1: delantera nueva y pocos tokens
- **Panel frontal** (`panel`): ventana local del dueño con estado en vivo (ventana/monitor autorizado, nivel, sesión y caducidad), vista previa de lo que ve la IA, registro reciente y botones grandes **Pausar/Reanudar**, **PÁNICO**, Cerrar sesión y Reactivar. WinForms desde PowerShell: sin dependencias nuevas y sin servidor web (nada escucha en red). `pause`/`resume` también por comando.
- **Capturas eco**: `screenshot eco` = JPEG reducido (ancho y calidad configurables) con respuesta JSON compacta de una línea (ruta, tamaño, escala, bytes y ahorro frente a PNG completo). `screenshot mini` = miniatura de orientación; `screenshot zoom x y w h` = recorte de zona a detalle. Si la pantalla **no cambió**, responde `sin_cambios` con **0 bytes** de imagen.
- **Árbol de texto** (`tree`): elementos de la ventana con nombre, tipo y coordenadas (UI Automation), para que la IA se oriente sin gastar una captura. `click-name "Guardar"` hace clic por nombre.
- **Coordenadas eco**: `click-eco x y` / `move-eco x y` convierten las coordenadas de la captura reducida a la ventana real.
- **Lotes compactos**: `batch pasos.json --compact` valida todo el lote de una vez, un solo consentimiento por nivel y una sola respuesta JSON corta. Auditoría de cada acción, como siempre.
- **Medidor de ahorro**: cada captura eco registra bytes y ahorro; el panel muestra la última y el total queda en `state\ahorro.json`.

![Panel de ManoSegura 2.1 (vista previa del diseño)](vistas/panel-manosegura.jpg)

Ejemplo medido con una imagen sintética 1920×1080 generada para esta versión: PNG completo 104.304 bytes; eco JPEG 960 px q65 **48.778 bytes (−53 %)**; mini 480 px **15.222 bytes (−85 %)**; zoom 600×400 **30.457 bytes**; sin cambios **0 bytes**. En pantallas reales con foto/vídeo el PNG crece mucho más que el JPEG, así que el ahorro suele ser mayor; el medidor lo calcula con tus capturas reales.

### Novedades 2.0
- **Ratón completo**: `move`, `click` (izquierdo/derecho/doble/central), `drag`, `scroll`, siempre dentro de la ventana autorizada; coordenadas fuera de zona = rechazo.
- **Teclado**: `type` (Unicode), `paste`, `key` con combinaciones, solo con la ventana autorizada en foco; si el foco cambia, pausa y pide consentimiento de nuevo. Nunca escribe en campos de contraseña.
- **Ver pantalla**: captura de la ventana o del monitor autorizado (nunca otros monitores), zonas sensibles tapadas en negro (`OcultarZonas`) y cartel visible «CONTROL ACTIVO» en pantalla mientras dura el control.
- **Consola autorizada**: `console "comando"` con **lista blanca** configurable (`ConsolaPermitidos`, `console-list` para verla), consentimiento por comando o por sesión, salida capturada y registrada, timeout y **comandos destructivos bloqueados siempre** (format, shutdown, Remove-Item -Recurse, iex, descargas encadenadas…), aunque estén en la lista blanca.
- **Niveles de consentimiento**: `ver` (capturas) < `control` (ratón/teclado) < `consola`. La sesión de confianza guarda nivel y caducidad (`SesionMinutos`); un lote `batch` pide el nivel mayor que contenga.
- **Modo solo-lectura** (`SoloLectura`) y techo de nivel (`NivelMaximo`).
- **Emparejamiento local sin nube**: `token-new` genera un token en `state\token.txt` (nunca en el repo); con `RequerirToken: true` cada orden debe llevar `--token` o `MANOSEGURA_TOKEN`.
- **Auditoría local**: cada acción queda en `logs\auditoria.jsonl` con hora, nivel y resultado, además del registro `logs\manosegura.log`.
- **Pasos JSON validados**: esquema comprobado antes de pedir permiso (comandos, coordenadas, longitudes); un paso inválido rechaza el lote entero sin tocar nada.

### Seguridad (lo de la 1.0 se mantiene)
- Permiso por acción con diálogo en tu monitor (se cancela solo); sesión de confianza opcional con nivel y caducidad.
- **Pánico `Ctrl+Alt+P`**: mata las acciones en curso, quita el indicador, borra la sesión y desactiva ManoSegura. Solo `enable` (siempre confirmado) la reactiva.
- Reglas duras en el código: rechaza ventanas de login/contraseña, Gmail/correo web, X/Twitter y pagos/banca, antes y después de enfocar. Bloquea `Win`, `Alt+F4`, `Ctrl+Alt+Supr`, `Ctrl+Shift+Esc`.
- Todo ocurre en tu PC: sin nube, sin cuentas, sin telemetría. El registro no sale del equipo.

### ManoSegura frente a Remote Desktop Commander
| | ManoSegura 2.4 | Remote Desktop Commander |
|---|---|---|
| Alcance | Una ventana y un monitor por defecto; control total y administrador solo si tú los activas, con caducidad | Todo el equipo emparejado (archivos, terminal, procesos) |
| Permiso | Por acción o sesión con nivel y caducidad | Emparejamiento OAuth; acceso amplio tras conectar |
| Consola | Lista blanca + bloqueo de destructivos + registro | Terminal completa |
| Ratón/teclado/pantalla | Sí, solo en la zona autorizada; mano guante con ojos como ratón de la IA, el tuyo intacto | Según variante (capturas y control en algunas) |
| Panel del dueño | Panel local con estado, pausa, pánico y registro | Panel de la cuenta en la nube |
| Coste en tokens | Captura eco/mini/zoom, sin-cambios 0 bytes, árbol de texto, lotes compactos | Capturas completas según variante |
| Corte de emergencia | `Ctrl+Alt+P` al instante, desactiva la herramienta | Desconectar la sesión |
| Nube/cuentas | Ninguna; token local opcional | Cuenta y emparejamiento en la nube |
| Sistemas | Windows y Linux (Hyprland/Wayland/X11) | Windows, macOS y Linux |
| Archivos/procesos | No (a propósito) | Sí |

Honesto: si necesitas administrar todo un equipo a distancia de forma permanente o trabajar en macOS, Remote Desktop Commander cubre más. ManoSegura ahora también puede controlar todo y elevar privilegio, pero solo cuando tú lo activas, con caducidad, confirmación expresa en lo destructivo y pánico instantáneo; por defecto la IA **no puede** salirse de la ventana y el nivel que autorizaste.

### Instalación y uso
1. Descomprime el zip (p. ej. `D:\Tools\ManoSegura`).
2. Copia `config.example.json` a `config.json`; ejecuta `.\ManoSegura.ps1 monitors` y elige `TargetMonitor`.
3. Opcional: `.\ManoSegura.ps1 token-new` y pon `RequerirToken: true`.
4. Arranca el pánico: `.\ManoSegura.ps1 start-panic` (también arranca solo en la primera acción).

```powershell
$M = 'D:\Tools\ManoSegura\ManoSegura.ps1'
function mano { powershell -NoProfile -ExecutionPolicy Bypass -File $M @args }
mano list-windows
mano focus 123456
mano screenshot
mano click 200 140
mano drag 100 100 300 220
mano paste "hola"
mano key enter
mano console "git status"
mano batch examples\steps.example.json
```
`--dry-run` simula sin tocar nada. Códigos de salida: `0` OK, `2` rechazado, `3` cancelado por ti.

### Prueba exacta en tu Windows («Sin verificar» hasta hacerla)
1. `powershell -NoProfile -ExecutionPolicy Bypass -File tests\Test-Logica.ps1` → debe decir `94/94 tests OK` (sin ningún FALLO).
2. `.\ManoSegura.ps1 monitors` y `list-windows` con tu monitor objetivo en `config.json`.
3. Abre el Bloc de notas en ese monitor: `focus Notepad`, `screenshot` (mira `shots\latest.png`), `paste "prueba"`, `key enter`, `move 200 140`, `drag 50 50 200 120`.
4. `console "git --version"` (permitir) y `check-console "shutdown /s"` (debe decir BLOQUEADO sin ejecutar nada).
5. Con el control activo comprueba el cartel rojo «CONTROL ACTIVO»; pulsa `Ctrl+Alt+P` y confirma que ManoSegura queda desactivada hasta `enable`.
6. Revisa `logs\auditoria.jsonl`: cada acción con su hora y resultado.
7. 2.1: `panel` (estado, vista previa y botones), `screenshot eco` dos veces seguidas sin tocar nada (la segunda debe decir `sin_cambios`), `tree`, `click-name` con un botón visible, `batch examples\steps-eco.example.json --compact`, y Pausar desde el panel (toda orden debe rechazarse hasta Reanudar).
8. 2.2 Windows: con dos monitores, `monitors`, `monitor 1`, `focus` una ventana de ese monitor, `move 100 100` y `click 200 140`: la mano con ojos debe seguir desde arriba sin tapar el punto, tu ratón debe quedarse donde estaba, y el otro monitor sin cartel ni mano. Mueve la ventana al otro monitor y comprueba la pausa. `mano off` y `mano on`.
9. 2.4 Windows: `check-console "sudo ls"` (BLOQUEADO sin administrador), `total on` (confirma el aviso; `open notepad` debe abrir el Bloc de notas; `total off`), `admin on` (debe salir el aviso **UAC de Windows**; recházalo una vez y comprueba que sigue en modo normal, acéptalo y comprueba el indicador «ADMINISTRADOR» y `status`), `check-console "shutdown /s"` (CONFIRMAR, sin ejecutar) y `Ctrl+Alt+P` (apaga también total y administrador).
10. 2.4 Linux/TitanOS: `python3 linux/manosegura.py check-console "sudo ls"` (BLOQUEADO), `total on` + `open firefox` + `total off`, `admin on` (debe salir el **aviso de contraseña del sistema** pkexec/sudo; escribe tú la contraseña ahí, nunca en ManoSegura), `console "sudo ls"` dentro del modo, `admin off`, `panic` (apaga los modos).
11. 2.2 Linux/TitanOS («Sin verificar en Hyprland real»): `python3 linux/tests/test_logica.py` (56/56), `python3 linux/manosegura.py monitors`, `monitor <n>`, abre una app en ese monitor, `focus <titulo>`, `screenshot eco`, `move 100 100`, `click 200 140`, `console "git --version"`, `check-console "rm -rf /"` (BLOQUEADO), `pause`/`resume`/`panic`/`enable`. Requisitos: `grim`, `ydotool`+daemon con `/dev/uinput`, `zenity`, `python-gobject`+`gtk3` para la mano; reglas Hyprland sugeridas en `linux/mano_overlay.py`.

### Límites honestos
- Windows y Linux; por defecto sin acceso a archivos ni procesos fuera de la consola con lista blanca. En control total/administrador el alcance crece a todo el equipo con privilegio: actívalos solo mientras los necesites. En Wayland no hay árbol de elementos fiable (`click-name` solo Windows) y la restauración de tu cursor tras el clic no está garantizada.
- La consola ejecuta PowerShell con tu usuario: la lista blanca reduce el riesgo, no lo elimina; no añadas comandos que no entiendas.
- El cartel indicador y el diálogo de permiso son visibles para quien mire tu pantalla; las capturas pueden contener lo que se vea en la ventana autorizada (usa `OcultarZonas`).
- Sin verificar en Windows ni en Hyprland real: foco, arrastre, mano/ojos overlay, multimonitor, pánico y consola hasta completar las pruebas exactas.

---

## English

### What's new in 2.2
- **Two mice on screen**: yours, untouched, and the AI's own cursor — a gloved hand with eyes 👀 that moves doing the actions, following the action point from above (never covering it), travelling smoothly across the whole work monitor. Gestures per action; eyes look at the exact point, face you when asking consent, close when paused, vanish on panic. `move` only moves the hand; real clicks restore your cursor afterwards (Windows/X11; not guaranteed on Wayland).
- **Multi-monitor confinement**: `monitor <n|name|window>` locks the AI to one screen; the other stays free. Moving the window to another screen pauses and asks first.
- **Skill**: `skill/manosegura/SKILL.md` teaches an AI agent to drive ManoSegura on Windows and Linux.
- **Linux support** (`linux/manosegura.py`, stdlib Python): Hyprland (hyprctl/grim/ydotool, GTK click-through overlay), generic Wayland honesty, X11 (xdotool/maim), install hints instead of auto-installing, udev example for `/dev/uinput` you copy yourself.

### What's new in 2.1
- **Front panel** (`panel`): local owner window with live status, AI-view preview, recent log and big Pause/Panic/End-session/Reactivate buttons. WinForms from PowerShell, no web server, nothing listens on the network.
- **Token-saving control**: `screenshot eco|mini|zoom` (scaled JPEG, one-line JSON with bytes and savings), unchanged screen = `sin_cambios` with 0 image bytes, `tree` text element list, `click-name`, `click-eco` coordinate mapping, and `batch --compact` single-consent batches with one short JSON reply.

### What's new in 2.0
- **Full mouse**: `move`, `click` (left/right/double/middle), `drag`, `scroll`, always inside the authorized window; out-of-zone coordinates are refused.
- **Keyboard**: Unicode `type`, `paste`, `key` combos, only while the authorized window has focus; focus changes pause and re-ask. Never types into password fields.
- **Screen**: screenshot of the authorized window/monitor only (never other monitors), sensitive zones blacked out (`OcultarZonas`), visible "CONTROL ACTIVO" banner while control is active.
- **Authorized console**: `console "command"` with a configurable **allowlist**, per-command or per-session consent, captured and logged output, timeout, and **destructive commands always blocked**.
- **Consent levels** `ver` < `control` < `consola`, expiring trust sessions, read-only mode, level ceiling.
- **Local pairing, no cloud**: `token-new` creates a local token (never in the repo); `RequerirToken` enforces it.
- **Local audit log** `logs\auditoria.jsonl`; **validated JSON steps** checked before asking permission.

### ManoSegura vs Remote Desktop Commander
ManoSegura trades reach for containment: one window, one monitor, per-action consent with levels, allowlisted console, instant panic key, no cloud or accounts, Windows only, no file/process access. Remote Desktop Commander reaches the whole machine (files, terminal, processes) across Windows/macOS/Linux after OAuth pairing. If you need full remote administration, it covers more; if you need the AI to be unable to leave the box you authorized, ManoSegura is the safer tool.

### Install, test, limits
Unzip, copy `config.example.json` to `config.json`, set `TargetMonitor` from `monitors`, optionally `token-new` + `RequerirToken: true`. `--dry-run` simulates. Exit codes: `0` ok, `2` refused, `3` cancelled by you. Real window/console control is **unverified on Windows** until the exact test in the Spanish section passes on a real PC. The console runs as your user: the allowlist reduces risk, it does not remove it.

## Licencia / License
ManoSegura Source-Available License v1.0 (adapted from the CloudTerm SAL). Use it freely; don't modify, redistribute or sell it without permission. See LICENSE in the original repository.
