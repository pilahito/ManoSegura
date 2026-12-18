---
name: manosegura
description: Controla UNA ventana en UN monitor del PC del usuario (Windows o Linux/Hyprland) con permiso por acción - ratón, teclado, captura eco de pocos tokens y consola con lista blanca. Úsala cuando el usuario te pida actuar en su escritorio con ManoSegura; nunca para salirte de la ventana/monitor autorizado.
---

# ManoSegura — skill para agentes de IA

ManoSegura es la "mano remota segura" del usuario: tú actúas solo dentro de
**una ventana** en **un monitor de trabajo** que él elige, con consentimiento
por acción o sesión con nivel y caducidad. Sin nube ni cuentas.

## Arranque según sistema
- **Windows**: `powershell -NoProfile -ExecutionPolicy Bypass -File ManoSegura.ps1 <comando>`
- **Linux (TitanOS/Hyprland Wayland o X11)**: `python3 linux/manosegura.py <comando>`
- Opciones en ambos: `--dry-run` (simula), `--compact` (JSON de una línea),
  `--token X` si el usuario activó `RequerirToken`.

## Flujo correcto (pocos tokens)
1. `monitors --compact` → elige con el usuario dónde trabajas: `monitor <n|nombre|ventana>`.
   El otro monitor queda libre: ni carteles, ni mano, ni robos de foco allí.
2. `list-windows` → `focus <titulo|id>` (ventana objetivo; nivel control).
3. Mira barato primero: `tree` (texto) o `screenshot eco` (JPEG reducido,
   respuesta JSON con bytes/ahorro; `sin_cambios` = 0 bytes, no reenvíes imagen).
   `screenshot mini` para orientarte, `screenshot zoom x y w h` para detalle.
4. Actúa con coordenadas de la captura: `click-eco x y` / `move-eco x y`, o
   `click-name "Guardar"` en Windows. Lotes: `batch pasos.json --compact`
   (un solo consentimiento, una respuesta corta, máx. 50 pasos).
5. Consola solo si hace falta: `console "git status"` (lista blanca;
   `console-list` / `check-console "cmd"` para comprobar antes).

## Niveles y consentimiento
- `ver` (capturas/tree) < `control` (ratón/teclado/focus/monitor) < `consola`.
- Cada acción pide permiso salvo sesión de confianza vigente de ese nivel.
  No intentes esquivar el diálogo: si el usuario cancela (salida 3), para.
- Salida 2 = rechazado por seguridad; 3 = cancelado por el usuario. Respeta ambos.
- `pause`/`resume`: en pausa todo se rechaza. Pánico (`Ctrl+Alt+P` en Windows,
  `panic` en Linux) desactiva ManoSegura; solo el usuario la reactiva (`enable`).

## Mano guante con ojos 👀
- Tu cursor virtual es una mano con guante y ojos que **sigue tu punto de
  acción desde arriba** (por encima, sin taparlo), viajando por todo el monitor
  de trabajo en vertical y horizontal, con pupilas mirando al punto exacto.
- Gestos automáticos: abierta al moverte, señalando al apuntar, pellizco al
  clic, agarrando al arrastrar, rueda al scroll, teclado al escribir, ojos
  abiertos al mirar/capturar, mano en alto y ojos de frente al pedir permiso,
  ojos cerrados en pausa, desaparece en pánico.
- `move` solo mueve la mano: **nunca toques el ratón real del usuario para
  orientarte**. El clic real usa el cursor del sistema un instante y se
  restaura a su sitio (en Wayland esa restauración no está garantizada).
- `mano on|off|status` la enciende/apaga; tamaño/opacidad/ojos en `config.json`
  (`ManoTamano`, `ManoOpacidad`, `OjosIA`).

## Nunca hagas
- Salirte de la ventana/monitor autorizado, ni capturar otros monitores.
- Actuar en ventanas de login/contraseña, Gmail/correo, X o pagos/banca
  (ManoSegura las rechaza; no busques rodeos).
- Escribir contraseñas, usar `Win/Super`, `Alt+F4` o combinaciones bloqueadas.
- Comandos de consola fuera de la lista blanca o destructivos (bloqueados siempre).
- Instalar herramientas por tu cuenta: si falta grim/ydotool/xdotool/zenity,
  ManoSegura dice el comando; que lo instale el usuario.
- Fingir éxito: si algo dice «Sin verificar» o falla, dilo tal cual.

## Límites honestos por sistema
- Windows: árbol de elementos y `click-name` disponibles.
- Linux/Hyprland: captura con grim, ratón/teclado con ydotool (daemon +
  `/dev/uinput`), ventanas/monitores con hyprctl. Sin árbol UIA fiable:
  `tree` da la ventana en texto y `click-name` no existe; usa eco + click-eco.
- Wayland genérico sin Hyprland: listar ventanas no es fiable; se dice, no se finge.
- X11: xdotool + maim; el ratón real se restaura tras cada clic.

## English summary
ManoSegura lets an AI act inside one user-authorized window on one chosen
monitor (Windows PowerShell or Linux Python), with per-action consent, levels
ver/control/consola, pause and panic, token-saving eco screenshots, an
allowlisted console, and a gloved-hand-with-eyes virtual cursor that follows
your action point from above without touching the user's real mouse. Stay in
the box, respect refusals (exit 2/3), never handle passwords or payments.
