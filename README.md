# ManoSegura 3.1 🖐️👀🔒 — todo en Rust

![Portada de ManoSegura 3.0](vistas/portada-readme.jpg)

**Una ventana. Un monitor. Tu permiso. Pocos tokens. Dos ratones: el tuyo intacto y el de la IA con guante y ojos.**
**One window. One monitor. Your permission. Few tokens. Two mice: yours untouched, the AI's gloved with eyes.**
**一个窗口。一台显示器。由你授权。更省 Token。**
**ウィンドウは1つ。モニターは1台。許可はあなたが。トークンは節約。**

**ES** · Una «mano remota» segura para que un asistente de IA controle **una sola ventana** en **un monitor elegido** de tu PC — ratón, teclado, captura de pantalla y consola autorizada — siempre con tu permiso. Desde la 3.0 **todo el código es Rust**: un solo binario `manosegura` para Windows y Linux, con interfaz nativa egui de diseño propio.
**EN** · A safe "remote hand" that lets an AI assistant control **one window** on **one chosen monitor** — mouse, keyboard, screenshots and an authorized console — always with your permission. Since 3.0 **all the code is Rust**: a single `manosegura` binary for Windows and Linux with a native egui interface.

Sin nube, sin cuentas, sin telemetría. / No cloud, no accounts, no telemetry.

> **Estado / Status:** 3.1.0, mano con guante y ojos redibujada e interfaz en español, inglés, chino simplificado y japonés. Lógica pura con tests `cargo test` ejecutados en Linux; el control real está **«Sin verificar en Windows»** y **«Sin verificar en Hyprland real»** hasta las pruebas exactas de abajo.

---

## Español

### Novedades 3.0: todo en Rust e interfaz de verdad profesional
- **Un solo proyecto Cargo, un solo binario** `manosegura` para Windows y Linux. Fuera PowerShell y Python: la lógica, el panel, la mano con ojos, la consola autorizada y las capturas eco viven en Rust (`src/logica.rs`, `src/estado.rs`, `src/plataforma/`, `src/interfaz.rs`, `src/mano.rs`). En Windows se usa la API Win32 directa desde Rust; en Linux, herramientas del sistema invocadas con argumentos fijos sin shell (grim/hyprctl/ydotool en Hyprland, xdotool/maim en X11).
- **Interfaz premium propia** (egui): tema oscuro pulido con acento verde ManoSegura, tarjetas redondeadas con sombra, jerarquía tipográfica clara, iconos vectoriales dibujados en código, estados semánticos (verde activa, ámbar pausa, rojo pánico, violeta administrador/control total) y animaciones sutiles. Panel del dueño completo: cabecera con marca y estado, tarjetas de monitor/ventana/nivel/sesión/mano y ojos/ahorro de tokens, vista previa de lo que ve la IA, registro reciente con iconos, interruptores de control total y administrador con confirmación, selector de monitor y botones grandes Pausar/PÁNICO/Cerrar sesión/Reactivar. Textos en **español (es-ES), inglés, chino simplificado (简体中文) y japonés (日本語)**: selector en la cabecera del panel, aplicado sin reiniciar y guardado en `config.json` como `"Idioma": "es-ES"|"en"|"zh-CN"|"ja"` (una config antigua con `idioma_en` se respeta como migración). La fuente CJK se carga del sistema, sin incrustarla: si falta, el panel avisa con el paquete a instalar (Arch/CachyOS `noto-fonts-cjk`, Debian/Ubuntu `fonts-noto-cjk`; en Windows, el paquete de idioma chino/japonés).
- **Mano guante y ojos redibujados** en egui con acabado suave: es el ratón de la IA, sigue su punto de acción **desde arriba** sin taparlo, viajando por todo el monitor en vertical y horizontal, con gestos según la acción y pupilas mirando al punto exacto. Overlay transparente que deja pasar tus clics (`manosegura overlay`); tu ratón no se toca al moverse la mano y se restaura tras el clic real donde el sistema lo permite (en Wayland no está garantizado).
- **Mismos comandos y misma seguridad que la 2.4**: niveles `ver` < `control` < `consola`, consentimiento por acción o sesión con caducidad, capturas `eco`/`mini`/`zoom` con sin-cambios = 0 bytes, lotes compactos, consola con lista blanca (destructivos con confirmación expresa, catastróficos bloqueados siempre), pausa, pánico, auditoría local y token local opcional.
- **Control total y administrador, solo si tú los activas**: interruptores en el panel o `total on` / `admin on`, apagados por defecto y con caducidad. Administrador = aviso **UAC** en Windows o aviso de contraseña **pkexec/sudo** en Linux: **la contraseña la escribes tú en el aviso del sistema; ManoSegura nunca la ve, ni la guarda, ni la pasa por la IA**.
- **Skill incluida** (`skill/manosegura/SKILL.md`) actualizada a los comandos Rust, para que cualquier agente sepa usarla con pocos tokens y con tu permiso.

![Panel de ManoSegura 3.0](vistas/panel-manosegura.jpg)
![Mano guante con ojos y gestos 3.0](vistas/mano-gestos.jpg)

### ManoSegura frente a Remote Desktop Commander
| | ManoSegura 3.0 | Remote Desktop Commander |
|---|---|---|
| Alcance | Una ventana y un monitor por defecto; control total y administrador solo si tú los activas, con caducidad | Todo el equipo emparejado (archivos, terminal, procesos) |
| Permiso | Por acción o sesión con nivel y caducidad | Emparejamiento OAuth; acceso amplio tras conectar |
| Consola | Lista blanca + bloqueo de destructivos + registro | Terminal completa |
| Ratón/teclado/pantalla | Sí, solo en la zona autorizada; mano guante con ojos como ratón de la IA, el tuyo intacto | Según variante |
| Panel del dueño | Panel local nativo Rust con estado, pausa, pánico y registro | Panel de la cuenta en la nube |
| Coste en tokens | Captura eco/mini/zoom, sin-cambios 0 bytes, lotes compactos | Capturas completas según variante |
| Corte de emergencia | Pánico instantáneo, desactiva la herramienta y apaga los modos | Desconectar la sesión |
| Nube/cuentas | Ninguna; token local opcional | Cuenta y emparejamiento en la nube |
| Sistemas | Windows y Linux (Hyprland/Wayland/X11), un binario Rust | Windows, macOS y Linux |
| Archivos/procesos | No (a propósito) | Sí |

Honesto: si necesitas administrar todo un equipo a distancia de forma permanente o trabajar en macOS, Remote Desktop Commander cubre más. ManoSegura también puede controlar todo y elevar privilegio, pero solo cuando tú lo activas, con caducidad, confirmación expresa en lo destructivo y pánico instantáneo.

### Instalación y uso
Requiere Rust (rustup) para compilar; el binario resultante no necesita intérpretes.

```sh
cargo build --release --locked
./target/release/manosegura panel        # panel del dueño
./target/release/manosegura monitors
./target/release/manosegura monitor 0
./target/release/manosegura focus Notepad
./target/release/manosegura screenshot eco
./target/release/manosegura click-eco 100 60
./target/release/manosegura console "git status"
./target/release/manosegura batch examples/steps-eco.example.json --compact
```

Copia `config.example.json` a `config.json` junto al binario para ajustar
monitor, niveles, lista blanca, mano/ojos y caducidades. `--dry-run` simula
sin tocar nada; `--compact` responde JSON de una línea. Códigos de salida:
`0` OK, `2` rechazado por seguridad, `3` cancelado por ti.

En Linux/Hyprland hacen falta `grim`, `hyprctl` (viene con Hyprland),
`ydotool` con su daemon y acceso a `/dev/uinput` (regla udev de ejemplo en
`99-manosegura-uinput.rules.example`, para copiar tú), y `zenity` o `kdialog`
para los diálogos de permiso. Si falta algo, ManoSegura lo dice con el
comando de instalación; nunca instala nada automáticamente.

### Prueba exacta («Sin verificar» hasta hacerla)
1. `cargo test --locked` → todos los tests OK.
2. `manosegura monitors` y `list-windows` en tu PC; elige monitor con `monitor <n>`.
3. Abre una app en ese monitor: `focus <titulo>`, `screenshot eco` dos veces (la segunda debe decir `sin_cambios`), `move 100 100`, `click 200 140`: la mano con ojos sigue desde arriba sin tapar el punto y tu ratón se queda donde estaba.
4. `console "git --version"` (permitir) y `check-console "shutdown /s"` (CONFIRMAR, sin ejecutar); `check-console "sudo ls"` BLOQUEADO sin administrador.
5. `panel`: tarjetas, interruptores, Pausar (toda orden se rechaza) y Reanudar.
6. `total on` → `open` una app → `total off`. `admin on`: debe salir el aviso UAC (Windows) o de contraseña del sistema (Linux); recházalo una vez y comprueba que sigue en modo normal.
7. `panic`: ManoSegura desactivada y modos apagados hasta `enable`.
8. Revisa `logs/auditoria.jsonl`: cada acción con hora, nivel, ámbito y resultado.

### Límites honestos
- Windows y Linux; sin macOS. Por defecto sin acceso a archivos ni procesos fuera de la consola con lista blanca.
- El árbol de elementos UIA y `click-name` están «Sin verificar» en la 3.0: usa captura eco + `click-eco`.
- En Wayland la restauración de tu cursor tras el clic no está garantizada y listar ventanas fuera de Hyprland no es fiable; se dice, no se finge.
- La consola ejecuta con tu usuario (o con privilegio si activas administrador): la lista blanca reduce el riesgo, no lo elimina.

---

## English

### What's new in 3.0: all Rust, truly professional interface
ManoSegura 3.0 is a complete Rust rewrite of 2.4 with the same behavior and
safety model: one Cargo project, one `manosegura` binary for Windows and
Linux, native egui owner panel with a premium dark design, vector-drawn
gloved hand with eyes as the AI's own cursor following its action point from
above, eco/mini/zoom screenshots (unchanged screen = 0 image bytes), compact
batches, allowlisted console (destructive commands need the owner's express
confirmation, catastrophic ones are always blocked), pause/panic, local audit
log, and owner-only time-boxed full-control and admin modes (UAC on Windows,
pkexec/sudo prompt on Linux — the password is typed by you into the OS
prompt; ManoSegura never sees or stores it). UI in Spanish (es-ES), English, Simplified Chinese (简体中文) and Japanese (日本語), switchable from the panel header and saved in `config.json` as `Idioma`. Build
with `cargo build --release --locked`; run `manosegura panel`,
`manosegura monitors`, `manosegura screenshot eco`. Real desktop control is
**unverified on Windows and on real Hyprland** until the exact test in the
Spanish section passes on a real PC. If you need permanent full remote
administration or macOS, Remote Desktop Commander covers more; ManoSegura
trades reach for containment and token economy.

---

## 简体中文

**一个窗口。一台显示器。由你授权。更省 Token。两个鼠标：你的保持原样，AI 的是戴手套、长着眼睛的手。**

ManoSegura 是一只安全的“远程手”，让 AI 助手在你的电脑上控制**一个窗口**、**一台你选定的显示器**——鼠标、键盘、屏幕截图和经授权的控制台——始终需要你的许可。全部代码为 Rust：Windows 和 Linux 共用一个 `manosegura` 二进制文件，带原生 egui 所有者面板。无云端、无账号、无遥测。

**安全：** 权限级别 `ver` < `control` < `consola`，每次操作需同意或使用有期限的信任会话；控制台有白名单，破坏性命令需要你明确确认，灾难性命令永远被阻止；暂停和紧急停止随时可用；所有操作都记录在本地审计日志中。完全控制和管理员模式默认关闭，只有你本人可以启用且有期限（Windows 上是 UAC 提示，Linux 上是 pkexec/sudo 提示）：**密码由你在系统提示中输入，ManoSegura 永远看不到，也不会保存**。

**基本安装：** 需要 Rust（rustup）来编译；生成的二进制文件不需要解释器。

```sh
cargo build --release --locked
./target/release/manosegura panel        # 所有者面板
./target/release/manosegura monitors
./target/release/manosegura screenshot eco
```

面板界面提供 Español / English / 简体中文 / 日本語 四种语言，在面板顶部切换，立即生效并保存到 `config.json`（`"Idioma": "zh-CN"`）。中日文字体使用系统字体，不内置在程序中：Linux 请安装 CJK 字体（Arch/CachyOS：`noto-fonts-cjk`；Debian/Ubuntu：`fonts-noto-cjk`），Windows 请安装中文或日语语言包；如果缺少字体，面板会明确提示。真实桌面控制在 Windows 和真实 Hyprland 上仍为**未经验证**，需按西班牙语部分的准确测试步骤在真实电脑上验证。

---

## 日本語

**ウィンドウは1つ。モニターは1台。許可はあなたが。トークンは節約。マウスは2つ：あなたのものはそのまま、AIのものは目のある手袋の手です。**

ManoSeguraは安全な「リモートハンド」です。AIアシスタントがあなたのPCで**ウィンドウ1つ**を、**あなたが選んだモニター1台**で操作できます。マウス、キーボード、スクリーンショット、許可されたコンソール、すべてあなたの許可が必要です。コードはすべてRustで、WindowsとLinux向けに単一の `manosegura` バイナリとネイティブeguiオーナーパネルを提供します。クラウドもアカウントもテレメトリもありません。

**安全性：** 権限レベルは `ver` < `control` < `consola`。操作ごとの同意、または期限付き信頼セッションが必要です。コンソールには許可リストがあり、破壊的なコマンドにはあなたの明示的な確認が必要で、壊滅的なコマンドは常にブロックされます。一時停止と緊急停止はいつでも使え、すべての操作はローカル監査ログに記録されます。フルコントロールと管理者モードはデフォルトでオフで、あなただけが期限付きで有効にできます（WindowsではUAC、Linuxではpkexec/sudoのプロンプト）。**パスワードはシステムのプロンプトであなたが入力し、ManoSeguraが見ることも保存することもありません。**

**基本インストール：** コンパイルにはRust（rustup）が必要です。生成されたバイナリにインタプリタは不要です。

```sh
cargo build --release --locked
./target/release/manosegura panel        # オーナーパネル
./target/release/manosegura monitors
./target/release/manosegura screenshot eco
```

パネルは Español / English / 简体中文 / 日本語 の4言語に対応し、パネル上部で切り替えると即座に反映され、`config.json` に保存されます（`"Idioma": "ja"`）。中国語・日本語フォントは同梱せず、システムのものを使います。LinuxではCJKフォントをインストールしてください（Arch/CachyOS：`noto-fonts-cjk`、Debian/Ubuntu：`fonts-noto-cjk`）。Windowsでは中国語または日本語の言語パックをインストールしてください。フォントがない場合、パネルが明確に知らせます。実際のデスクトップ操作はWindowsと実Hyprlandでは**未検証**です。スペイン語セクションの正確なテスト手順を実機で確認してください。

## Licencia / License
ManoSegura Source-Available License v1.0. Dependencias y créditos en
`CREDITOS.md`. / Dependencies and credits in `CREDITOS.md`.
