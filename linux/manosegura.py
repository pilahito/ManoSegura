#!/usr/bin/env python3
"""ManoSegura 2.4 para Linux (TitanOS/Hyprland Wayland y X11).

Mismo modelo que en Windows: una ventana, un monitor de trabajo, niveles
ver/control/consola, consentimiento por accion, pausa, panico, auditoria,
capturas eco de pocos tokens, mano guante con ojos que sigue desde arriba.

Python 3 stdlib + herramientas del sistema (grim/ydotool/hyprctl en Wayland,
xdotool/maim en X11): sin dependencias pip. Nunca instala nada solo.
"""
import json, os, re, shutil, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import logica as L

VERSION = "2.4.0"
CFG_DEF = {"TargetMonitor": "primary", "NivelMaximo": "consola", "SoloLectura": False,
           "SesionMinutos": 30, "RequerirToken": False, "ConfirmTimeoutSec": 20,
           "ConsolaPermitidos": [], "ConsolaCarpeta": "", "ConsolaTimeoutSec": 60,
           "CapturaAnchoEco": 960, "CapturaAnchoMini": 480, "CapturaSinCambios": True,
           "ManoGuante": True, "ManoTamano": 72, "ManoOpacidad": 0.92,
           "RestaurarRaton": True, "OjosIA": True, "OcultarZonas": [],
           "TotalMinutos": 30, "AdminMinutos": 15, "ConsolaPermitidosAdmin": []}
STATE = ROOT / "state"; LOGS = ROOT / "logs"; SHOTS = ROOT / "shots"
for d in (STATE, LOGS, SHOTS): d.mkdir(exist_ok=True)
DRY = "--dry-run" in sys.argv or os.environ.get("MANOSEGURA_DRYRUN") == "1"
COMPACT = "--compact" in sys.argv
TOKEN = os.environ.get("MANOSEGURA_TOKEN", "")
args = []
i = 1
while i < len(sys.argv):
    a = sys.argv[i]
    if a in ("--dry-run", "--compact"): i += 1
    elif a == "--token" and i + 1 < len(sys.argv): TOKEN = sys.argv[i+1]; i += 2
    else: args.append(a); i += 1
CMD = args[0] if args else "help"; REST = args[1:]

def cargar_cfg():
    cfg = dict(CFG_DEF)
    f = ROOT / "config.json"
    if f.exists():
        try:
            j = json.loads(f.read_text(encoding="utf-8"))
            for k in cfg:
                if k in j and j[k] not in (None, ""): cfg[k] = j[k]
        except Exception as e:
            print(f"ERROR: config.json no valido: {e}", file=sys.stderr); sys.exit(2)
    if os.environ.get("MANOSEGURA_MONITOR"): cfg["TargetMonitor"] = os.environ["MANOSEGURA_MONITOR"]
    return cfg
CFG = cargar_cfg()

class ManoError(Exception):
    def __init__(self, msg, code=2): super().__init__(msg); self.code = code

def log(m):
    try:
        with open(LOGS / "manosegura.log", "a", encoding="utf-8") as f:
            f.write(f"{time.strftime('%Y-%m-%d %H:%M:%S')} [{os.getpid()}] {m}\n")
    except OSError: pass
def get_modos():
    if MODOS_F.exists():
        try: return json.loads(MODOS_F.read_text(encoding="utf-8"))
        except Exception: pass
    return {}
def total_activo(): return L.modo_activo(get_modos().get("total_hasta"), time.time())
def admin_activo(): return L.modo_activo(get_modos().get("admin_hasta"), time.time())
def guardar_modos(**kw):
    m = get_modos(); m.update(kw)
    MODOS_F.write_text(json.dumps(m, ensure_ascii=False), encoding="utf-8")
def audit(nivel, accion, detalle, resultado):
    try:
        with open(LOGS / "auditoria.jsonl", "a", encoding="utf-8") as f:
            f.write(json.dumps({"hora": time.strftime("%Y-%m-%d %H:%M:%S"), "nivel": nivel,
                                "ambito": "total" if total_activo() else "ventana",
                                "admin": admin_activo(),
                                "accion": accion, "detalle": str(detalle)[:200],
                                "resultado": resultado}, ensure_ascii=False) + "\n")
    except OSError: pass
def fail(m): log(f"RECHAZADO: {m}"); audit("", CMD, m, "rechazado"); raise ManoError(m, 2)
def cancelled(m): log(f"CANCELADO: {m}"); audit("", CMD, m, "cancelado"); raise ManoError(f"CANCELADO: {m}", 3)

# ---------- entorno y herramientas ----------
def entorno():
    if os.environ.get("HYPRLAND_INSTANCE_SIGNATURE"): return "hyprland"
    if os.environ.get("WAYLAND_DISPLAY"): return "wayland"
    if os.environ.get("DISPLAY"): return "x11"
    return "sin-escritorio"
ENV = entorno()
INSTALAR = {
    "grim":     ("sudo pacman -S grim", "sudo apt install grim"),
    "ydotool":  ("sudo pacman -S ydotool  (y activa ydotoold: systemctl --user enable --now ydotool)",
                 "sudo apt install ydotool"),
    "hyprctl":  ("viene con Hyprland (sudo pacman -S hyprland)", "no aplica fuera de Hyprland"),
    "wlr-randr":("sudo pacman -S wlr-randr", "sudo apt install wlr-randr"),
    "xdotool":  ("sudo pacman -S xdotool", "sudo apt install xdotool"),
    "maim":     ("sudo pacman -S maim", "sudo apt install maim"),
    "zenity":   ("sudo pacman -S zenity", "sudo apt install zenity"),
}
def exigir(herramienta, para):
    if shutil.which(herramienta): return
    arch, deb = INSTALAR.get(herramienta, ("", ""))
    fail(f"Falta '{herramienta}' para {para}. Instala tu: Arch/CachyOS: {arch} | Debian/Ubuntu: {deb}. "
         "ManoSegura nunca instala nada automaticamente.")
def correr(cmd, timeout=15):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)

# ---------- estado: pausa, panico, sesion, token ----------
DISABLED = STATE / "disabled.flag"; PAUSED = STATE / "paused.flag"
TRUST = STATE / "trust.json"; TARGET = STATE / "target.json"
MONITOR_F = STATE / "monitor.txt"; MANO_F = STATE / "mano.json"; MANO_OFF = STATE / "mano-off.flag"
LAST_SHOT = STATE / "last-shot.json"; AHORRO = STATE / "ahorro.json"; TOKEN_F = STATE / "token.txt"
MODOS_F = STATE / "modos.json"  # control total / administrador (solo los activa el dueno, con caducidad)

def assert_enabled():
    if DISABLED.exists(): fail("ManoSegura esta DESACTIVADA (panico). El usuario debe reactivarla con: enable")
    if PAUSED.exists(): fail("ManoSegura esta EN PAUSA por el usuario (resume para seguir).")
def assert_token():
    if not CFG["RequerirToken"]: return
    if not TOKEN_F.exists(): fail("RequerirToken activo pero no hay token. El usuario debe ejecutar: token-new")
    if TOKEN != TOKEN_F.read_text().strip(): fail("Token de emparejamiento ausente o incorrecto (--token o MANOSEGURA_TOKEN).")
def get_trust():
    if TRUST.exists():
        try:
            t = json.loads(TRUST.read_text(encoding="utf-8"))
            if t["hasta"] > time.time(): return t
        except Exception: pass
    return None
def trust_cubre(nivel):
    t = get_trust(); return bool(t) and L.nivel_valor(nivel) <= L.nivel_valor(t["nivel"])
def assert_nivel(cmd):
    nivel = L.nivel_comando(cmd)
    if nivel and not L.nivel_permitido(nivel, CFG["NivelMaximo"], bool(CFG["SoloLectura"])):
        fail(f"Nivel no permitido: '{cmd}' exige '{nivel}' y NivelMaximo es '{CFG['NivelMaximo']}'"
             + (" (modo solo-lectura)" if CFG["SoloLectura"] else "") + ".")
    return nivel

BLOQUEADAS = re.compile(r"(?i)(\blog ?in\b|\bsign ?in\b|\bsign ?up\b|iniciar sesi|contrase|password|"
    r"\b2fa\b|gmail|mail\.google|outlook\.live|x\.com|twitter|paypal|stripe|checkout|\bpago\b|"
    r"\bpagar\b|payment|billing|tarjeta|credit card|\bbank|\bbanco|bizum|transferencia|wallet|"
    r"coinbase|binance|crypto|cripto)")
def assert_allowed(titulo):
    if BLOQUEADAS.search(titulo or ""):
        fail(f"Ventana PROHIBIDA por reglas de seguridad (login/contrasena, Gmail, X, pagos): '{titulo}'")
    return titulo

# ---------- mano guante con ojos (desde arriba, sin tocar tu raton) ----------
def mano_activa(): return bool(CFG["ManoGuante"]) and not MANO_OFF.exists()
def set_mano(gesto, x, y, visible=True):
    if gesto not in L.GESTOS: gesto = "abierta"
    try:
        MANO_F.write_text(json.dumps({"gesto": gesto, "x": int(x), "y": int(y),
            "visible": bool(visible and mano_activa()), "ojos": bool(CFG["OjosIA"]),
            "desde_arriba": True, "hora": time.strftime("%Y-%m-%dT%H:%M:%S")}), encoding="utf-8")
    except OSError: pass
    if visible and not DRY: ensure_overlay()
def hide_mano(): set_mano("oculta", 0, 0, False)
def ensure_overlay():
    """Overlay GTK click-through si hay PyGObject; si no, degrada con honestidad."""
    if not mano_activa(): return
    lock = STATE / "mano-overlay.pid"
    if lock.exists():
        try:
            os.kill(int(lock.read_text().strip()), 0); return
        except Exception: pass
    try:
        import gi  # noqa
    except Exception:
        log("Mano guante: sin PyGObject (python-gobject) no hay overlay fiable en este entorno; "
            "la mano se muestra solo como indicador en panel/status. Instala tu: "
            "Arch/CachyOS: sudo pacman -S python-gobject gtk3 | Debian/Ubuntu: sudo apt install python3-gi gir1.3-gtk-3.0")
        return
    p = subprocess.Popen([sys.executable, str(Path(__file__).parent / "mano_overlay.py")],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    lock.write_text(str(p.pid))

# ---------- monitores y ventanas por entorno ----------
def monitores():
    if ENV == "hyprland" and shutil.which("hyprctl"):
        r = correr(["hyprctl", "monitors", "-j"])
        if r.returncode == 0:
            out = []
            for m in json.loads(r.stdout):
                escala = m.get("scale", 1) or 1
                out.append({"nombre": m["name"], "id": m.get("description", ""),
                            "primario": bool(m.get("focused")),
                            "bounds": {"x": m["x"], "y": m["y"],
                                       "w": int(m["width"]/escala), "h": int(m["height"]/escala)}})
            return out
    if ENV in ("wayland", "hyprland"):
        exigir("wlr-randr", "listar monitores en Wayland (o usa Hyprland/hyprctl)")
        r = correr(["wlr-randr", "--json"])
        if r.returncode == 0:
            return [{"nombre": m["name"], "id": m.get("description", ""), "primario": i == 0,
                     "bounds": {"x": m["position"]["x"], "y": m["position"]["y"],
                                "w": m["modes"][0]["width"], "h": m["modes"][0]["height"]}}
                    for i, m in enumerate(json.loads(r.stdout)) if m.get("enabled", True)]
    if ENV == "x11":
        exigir("xdotool", "listar monitores en X11")
        r = correr(["xrandr", "--query"]) if shutil.which("xrandr") else None
        out = []
        if r and r.returncode == 0:
            for linea in r.stdout.splitlines():
                m = re.match(r"^(\S+) connected( primary)? (\d+)x(\d+)\+(\d+)\+(\d+)", linea)
                if m:
                    out.append({"nombre": m.group(1), "id": "", "primario": bool(m.group(2)),
                                "bounds": {"x": int(m.group(5)), "y": int(m.group(6)),
                                           "w": int(m.group(3)), "h": int(m.group(4))}})
            if out: return out
    fail(f"No puedo listar monitores en este entorno ({ENV}). En TitanOS/Hyprland hace falta hyprctl; "
         "en otro Wayland, wlr-randr; en X11, xrandr+xdotool.")
def monitor_trabajo():
    mons = monitores()
    if MONITOR_F.exists():
        i = L.resolver_monitor(MONITOR_F.read_text().strip(), mons)
        if i >= 0: return i, mons[i], mons
    i = L.resolver_monitor(str(CFG["TargetMonitor"]), mons)
    if i < 0: fail(f"No encuentro el monitor '{CFG['TargetMonitor']}'. Usa: monitors")
    return i, mons[i], mons

def ventanas():
    if ENV == "hyprland" and shutil.which("hyprctl"):
        r = correr(["hyprctl", "clients", "-j"])
        if r.returncode == 0:
            return [{"id": c["address"], "titulo": c.get("title", ""), "proceso": c.get("class", ""),
                     "rect": {"x": c["at"][0], "y": c["at"][1], "w": c["size"][0], "h": c["size"][1]},
                     "monitor": c.get("monitor")} for c in json.loads(r.stdout) if c.get("mapped", True)]
    if ENV == "x11":
        exigir("xdotool", "listar ventanas en X11")
        r = correr(["xdotool", "search", "--onlyvisible", "--name", ".*"])
        out = []
        for wid in r.stdout.split():
            t = correr(["xdotool", "getwindowname", wid]).stdout.strip()
            g = correr(["xdotool", "getwindowgeometry", "--shell", wid]).stdout
            d = dict(re.findall(r"(\w+)=(-?\d+)", g))
            if t and d:
                out.append({"id": wid, "titulo": t, "proceso": "",
                            "rect": {"x": int(d["X"]), "y": int(d["Y"]),
                                     "w": int(d["WIDTH"]), "h": int(d["HEIGHT"])}, "monitor": None})
        return out
    fail(f"Listar ventanas en Wayland generico no es fiable sin el compositor ({ENV}); "
         "en Hyprland se usa hyprctl clients. Sin fingir: usa TitanOS/Hyprland o X11.")
def objetivo():
    if not TARGET.exists(): fail("No hay ventana objetivo. Usa: focus <titulo|id>")
    t = json.loads(TARGET.read_text(encoding="utf-8"))
    for v in ventanas():
        if v["id"] == t["id"]: return v
    fail("La ventana objetivo ya no existe.")
def assert_en_monitor(v):
    if total_activo():  # control total del dueno: cualquier ventana/monitor
        return -1, {"nombre": "todo el equipo", "bounds": v["rect"]}
    i, mon, mons = monitor_trabajo()
    if not L.rect_en_monitor(v["rect"], mon["bounds"]):
        PAUSED.write_text(time.strftime("%Y-%m-%dT%H:%M:%S"))
        b = mon["bounds"]; set_mano("espera", b["x"]+90, b["y"]+110)
        donde = L.monitor_de_rect(v["rect"], mons)
        pista = (f"Ahora esta en el monitor {donde}. Para trabajar alli: monitor {donde} y luego resume."
                 if donde >= 0 else "Esta entre pantallas o fuera. Muevela entera a un monitor y luego resume.")
        fail(f"PAUSA: la ventana ya no esta entera en el monitor de trabajo {mon['nombre']}. "
             f"No sigo en otra pantalla sin tu permiso. {pista}")
    return i, mon

# ---------- consentimiento ----------
def confirmar(desc, nivel="control", sin_sesion=False):
    try:
        b = monitor_trabajo()[1]["bounds"]; set_mano("espera", b["x"]+90, b["y"]+110)
    except Exception:
        pass  # sin escritorio (dry-run): la mano espera no tiene donde ponerse
    if DRY: print(f"[dry-run] pediria permiso (nivel {nivel}): {desc}"); return True
    if not sin_sesion and trust_cubre(nivel):
        log(f"AUTO (sesion nivel {nivel}): {desc}"); audit(nivel, "consentimiento", desc, "auto-sesion"); return True
    texto = f"El asistente quiere hacer (nivel: {nivel}):\n{desc}\n\nPanico: comando panic (bind en Hyprland, ver README)."
    ok = False
    if shutil.which("zenity"):
        r = correr(["zenity", "--question", "--title=ManoSegura - confirmar accion",
                    f"--text={texto}", "--ok-label=Permitir", "--cancel-label=Cancelar",
                    f"--timeout={int(CFG['ConfirmTimeoutSec'])}"])
        ok = r.returncode == 0
    elif shutil.which("kdialog"):
        ok = correr(["kdialog", "--title", "ManoSegura - confirmar accion", "--yesno", texto]).returncode == 0
    elif sys.stdin.isatty():
        print(texto); ok = input("Permitir? [s/N] ").strip().lower() in ("s", "si", "sí", "y", "yes")
    else:
        fail("Sin dialogo de consentimiento disponible (instala zenity: sudo pacman -S zenity / "
             "sudo apt install zenity). Sin permiso visible no actuo.")
    if DISABLED.exists(): ok = False
    audit(nivel, "consentimiento", desc, "permitido" if ok else "cancelado")
    return ok

def preparar(desc, nivel="control"):
    assert_enabled(); assert_token()
    v = objetivo(); assert_allowed(v["titulo"]); assert_en_monitor(v)
    if not BATCH_OK and not confirmar(f"{desc}\nVentana: {v['titulo']}", nivel): cancelled(desc)
    assert_enabled()
    v = objetivo(); assert_allowed(v["titulo"]); assert_en_monitor(v)
    if ENV == "hyprland" and shutil.which("hyprctl") and not DRY:
        correr(["hyprctl", "dispatch", "focuswindow", f"address:{v['id']}"])
    elif ENV == "x11" and not DRY:
        correr(["xdotool", "windowactivate", "--sync", str(v["id"])])
    return v

# ---------- raton/teclado: tu raton real no se toca salvo el instante del clic ----------
def cursor_real():
    if ENV == "x11" and shutil.which("xdotool"):
        r = correr(["xdotool", "getmouselocation", "--shell"])
        d = dict(re.findall(r"(\w+)=(-?\d+)", r.stdout))
        if d: return int(d["X"]), int(d["Y"])
    return None  # Wayland: el compositor no expone la posicion; limite honesto documentado
def con_cursor_sistema(fn):
    antes = cursor_real()
    try: fn()
    finally:
        if antes and CFG["RestaurarRaton"] and not DRY and ENV == "x11":
            correr(["xdotool", "mousemove", str(antes[0]), str(antes[1])])
def raton_mover_abs(x, y):
    if ENV in ("wayland", "hyprland"):
        exigir("ydotool", "mover el cursor virtual en Wayland (daemon ydotoold + /dev/uinput)")
        correr(["ydotool", "mousemove", "--absolute", "-x", str(x), "-y", str(y)])
    else:
        exigir("xdotool", "mover el raton en X11"); correr(["xdotool", "mousemove", str(x), str(y)])
def raton_clic(btn):
    if ENV in ("wayland", "hyprland"):
        exigir("ydotool", "hacer clic en Wayland")
        codigo = {"left": "0xC0", "right": "0xC1", "middle": "0xC2"}[btn]
        correr(["ydotool", "click", codigo])
        if btn == "double": correr(["ydotool", "click", "0xC0"])
    else:
        n = {"left": "1", "middle": "2", "right": "3", "double": "1"}[btn]
        correr(["xdotool", "click", "--repeat", "2" if btn == "double" else "1", n])
def teclado_texto(texto):
    if ENV in ("wayland", "hyprland"):
        exigir("ydotool", "escribir en Wayland"); correr(["ydotool", "type", "--", texto], timeout=60)
    else:
        exigir("xdotool", "escribir en X11"); correr(["xdotool", "type", "--clearmodifiers", "--", texto], timeout=60)
def teclado_combo(combo):
    if re.search(r"(?i)alt\+f4|ctrl\+alt\+(del|delete)|ctrl\+shift\+esc", combo):
        fail(f"Combinacion bloqueada: {combo}")
    if re.search(r"(?i)\bwin\b|\bsuper\b", combo): fail("La tecla Super/Windows no esta permitida.")
    if ENV in ("wayland", "hyprland"):
        exigir("ydotool", "pulsar teclas en Wayland")
        # ydotool key usa codigos evdev; combinaciones comunes traducidas, resto con honestidad.
        mapa = {"enter": "28:1 28:0", "tab": "15:1 15:0", "esc": "1:1 1:0", "escape": "1:1 1:0",
                "backspace": "14:1 14:0", "delete": "111:1 111:0", "space": "57:1 57:0",
                "up": "103:1 103:0", "down": "108:1 108:0", "left": "105:1 105:0", "right": "106:1 106:0"}
        c = combo.lower()
        if c in mapa: correr(["ydotool", "key"] + mapa[c].split())
        elif c.startswith("ctrl+") and len(c) == 6:
            letra = c[-1]; codigos = {chr(97+i): v for i, v in enumerate(
                [30,48,46,32,18,33,34,35,23,36,37,38,50,49,24,25,16,19,31,20,22,47,17,45,21,44])}
            k = codigos[letra]
            correr(["ydotool", "key", "29:1", f"{k}:1", f"{k}:0", "29:0"])
        else:
            fail(f"Combinacion '{combo}' no traducida para ydotool en esta version; usa type o una tecla simple/Ctrl+letra.")
    else:
        exigir("xdotool", "pulsar teclas en X11")
        correr(["xdotool", "key", "--clearmodifiers", combo.replace("ctrl", "ctrl").replace("enter", "Return")])

# ---------- capturas eco ----------
def capturar(rect, ruta_png, escala=1.0):
    geo = f"{rect['x']},{rect['y']} {rect['w']}x{rect['h']}"
    if ENV in ("wayland", "hyprland"):
        exigir("grim", "capturar en Wayland")
        cmd = ["grim", "-g", geo]
        if escala != 1.0: cmd += ["-s", str(escala)]
        r = correr(cmd + [str(ruta_png)])
    else:
        if shutil.which("maim"):
            r = correr(["maim", "-g", f"{rect['w']}x{rect['h']}+{rect['x']}+{rect['y']}", str(ruta_png)])
        else:
            exigir("maim", "capturar en X11 (o instala scrot)"); r = None
    if r is None or r.returncode != 0 or not Path(ruta_png).exists():
        fail(f"La captura fallo en {ENV}: {(r.stderr.strip() if r else '')[:200]}")
def shot_eco(rect, modo, max_ancho):
    if DRY: return f"[dry-run] captura {modo} de {rect} (max {max_ancho} px)"
    escala = L.escala_captura(rect["w"], max_ancho)
    tmp_full = SHOTS / "tmp-full.png"; capturar(rect, tmp_full, 1.0)
    bytes_full = tmp_full.stat().st_size
    ruta = SHOTS / f"shot_{time.strftime('%Y%m%d_%H%M%S')}_{modo}.png"
    capturar(rect, ruta, escala)
    datos = ruta.read_bytes(); h = L.hash_bytes(datos)
    prev = {}
    if LAST_SHOT.exists():
        try: prev = json.loads(LAST_SHOT.read_text(encoding="utf-8"))
        except Exception: prev = {}
    w2, h2 = max(1, round(rect["w"]*escala)), max(1, round(rect["h"]*escala))
    if CFG["CapturaSinCambios"] and prev.get("hash") == h and prev.get("modo") == modo:
        ruta.unlink(missing_ok=True); audit("ver", "screenshot", f"{modo} sin cambios", "sin-cambios")
        return L.respuesta_compacta({"ok": True, "cmd": "screenshot", "sin_cambios": True,
                                     "bytes": 0, "w": w2, "h": h2, "escala": escala})
    shutil.copy(ruta, SHOTS / "latest.png")
    ahorro = L.ahorro_pct(len(datos), bytes_full)
    LAST_SHOT.write_text(json.dumps({"hash": h, "modo": modo, "ruta": str(ruta), "w": w2, "h": h2,
        "orig_w": rect["w"], "orig_h": rect["h"], "escala": escala, "bytes": len(datos),
        "bytes_full": bytes_full, "ahorro_pct": ahorro}), encoding="utf-8")
    audit("ver", "screenshot", f"{modo} {len(datos)}B ahorro {ahorro}%", "hecho")
    return L.respuesta_compacta({"ok": True, "cmd": "screenshot", "ruta": str(ruta), "w": w2, "h": h2,
        "orig_w": rect["w"], "orig_h": rect["h"], "escala": escala, "bytes": len(datos),
        "ahorro_pct": ahorro})

# ---------- consola ----------
def do_console(comando):
    assert_enabled(); assert_token()
    cl = L.clasificar_consola(comando, CFG["ConsolaPermitidos"], CFG["ConsolaPermitidosAdmin"],
                               admin_activo(), total_activo())
    if cl["clase"] == "bloqueado": fail(cl["motivo"])
    if cl["clase"] == "confirmar":
        # Destructivo: confirmacion expresa del dueno, accion a accion (sin sesion ni lote).
        if not confirmar(f"COMANDO DESTRUCTIVO. Confirmas ejecutarlo?\n{comando}", "consola", sin_sesion=True):
            cancelled(f"console {comando}")
    elif not BATCH_OK and not confirmar(f"Ejecutar en consola autorizada:\n{comando}", "consola"):
        cancelled(f"console {comando}")
    assert_enabled()
    if cl["sudo"]:
        return do_console_sudo(cl["comando"])
    try:
        b = monitor_trabajo()[1]["bounds"]; set_mano("teclado", b["x"]+90, b["y"]+b["h"]-90)
    except Exception:
        pass
    if DRY: return f"[dry-run] ejecutaria en consola: {comando}"
    carpeta = os.path.expandvars(CFG["ConsolaCarpeta"]) if CFG["ConsolaCarpeta"] else str(ROOT)
    try:
        r = subprocess.run(["bash", "-c", comando], capture_output=True, text=True,
                           timeout=int(CFG["ConsolaTimeoutSec"]), cwd=carpeta)
    except subprocess.TimeoutExpired:
        audit("consola", "console", comando, "timeout")
        fail(f"Consola: el comando supero {CFG['ConsolaTimeoutSec']} s y fue detenido: {comando}")
    salida = r.stdout[:20000]
    audit("consola", "console", comando, f"exit {r.returncode}")
    txt = f"OK consola (exit {r.returncode}) en {carpeta}\n{salida}"
    if r.stderr: txt += f"\n[stderr]\n{r.stderr[:4000]}"
    return txt.rstrip()

# ---------- acciones ----------
BATCH_OK = False
def do_console_sudo(comando):
    """Comando con privilegio: pkexec (aviso grafico del sistema) o sudo -n tras
    el sudo -v del dueno. La contrasena la escribe el usuario en el aviso del
    sistema; ManoSegura nunca la ve, la guarda ni la pasa por argumentos."""
    import shlex
    argv = shlex.split(comando)
    if not argv: fail("sudo sin comando")
    if DRY: return f"[dry-run] ejecutaria con privilegio (pkexec/sudo, contrasena solo en el aviso del sistema): {comando}"
    if shutil.which("pkexec"):
        cmd = ["pkexec"] + argv
    elif shutil.which("sudo"):
        cmd = ["sudo", "-n"] + argv  # sin contrasena por aqui: vale la sesion sudo del dueno
    else:
        fail("Sin pkexec ni sudo. Instala tu: Arch/CachyOS: sudo pacman -S polkit | "
             "Debian/Ubuntu: sudo apt install policykit-1. ManoSegura no instala nada solo.")
    carpeta = os.path.expandvars(CFG["ConsolaCarpeta"]) if CFG["ConsolaCarpeta"] else str(ROOT)
    try:
        r = subprocess.run(cmd, capture_output=True, text=True,
                           timeout=int(CFG["ConsolaTimeoutSec"]), cwd=carpeta)
    except subprocess.TimeoutExpired:
        audit("consola", "console-sudo", comando, "timeout")
        fail(f"Consola sudo: supero {CFG['ConsolaTimeoutSec']} s y fue detenido: {comando}")
    audit("consola", "console-sudo", comando, f"exit {r.returncode}")
    salida = (r.stdout or "")[:20000]
    txt = f"OK consola sudo (exit {r.returncode}) en {carpeta}\n{salida}"
    if r.stderr: txt += f"\n[stderr]\n{r.stderr[:4000]}"
    return txt.rstrip()

def do_open(app):
    """Abrir una aplicacion: solo en modo control total activado por el dueno."""
    assert_enabled(); assert_token()
    motivo = L.ambito_permite("open", total_activo())
    if motivo: fail(motivo)
    if any(c in app for c in ";&|`$<>"):
        fail("open: nombre de aplicacion sin metacaracteres de shell.")
    if not BATCH_OK and not confirmar(f"Abrir aplicacion (control total):\n{app}", "control"):
        cancelled(f"open {app}")
    assert_enabled()
    if DRY: return f"[dry-run] abriria la aplicacion: {app}"
    import shlex
    argv = shlex.split(app)
    exe = shutil.which(argv[0]) if argv else None
    if not exe: fail(f"No encuentro la aplicacion '{argv[0] if argv else app}' en el PATH.")
    subprocess.Popen([exe] + argv[1:], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     start_new_session=True)
    audit("control", "open", app, "hecho")
    return f"OK abierta: {app}"

def do_action(c, a):
    global BATCH_OK
    assert_nivel(c)
    if c == "focus":
        assert_enabled(); assert_token()
        q = " ".join(a)
        if not q: fail("Uso: focus <titulo|id>")
        vs = [v for v in ventanas() if v["id"] == q] or [v for v in ventanas() if q.lower() in v["titulo"].lower()]
        if len(vs) != 1: fail(f"Coinciden {len(vs)} ventanas con '{q}'. Usa list-windows.")
        v = vs[0]; assert_allowed(v["titulo"]); assert_en_monitor(v)
        if not BATCH_OK and not confirmar(f"Elegir como ventana objetivo:\n{v['titulo']}", "control"):
            cancelled("focus")
        if not DRY:
            TARGET.write_text(json.dumps({"id": v["id"], "titulo": v["titulo"]}), encoding="utf-8")
            if ENV == "hyprland": correr(["hyprctl", "dispatch", "focuswindow", f"address:{v['id']}"])
            elif ENV == "x11": correr(["xdotool", "windowactivate", "--sync", str(v["id"])])
        r = v["rect"]; set_mano("senalar", r["x"]+r["w"]//2, r["y"]+r["h"]//2)
        audit("control", "focus", v["titulo"], "hecho")
        return f"Objetivo: {v['id']} {v['titulo']} {r}"
    if c == "monitor":
        assert_enabled(); assert_token()
        spec = " ".join(a)
        if not spec: fail("Uso: monitor <numero|nombre|ventana>")
        mons = monitores()
        if spec == "ventana":
            idx = L.monitor_de_rect(objetivo()["rect"], mons)
            if idx < 0: fail("La ventana objetivo esta entre pantallas; muevela entera a un monitor primero.")
        else:
            idx = L.resolver_monitor(spec, mons)
            if idx < 0: fail(f"No encuentro el monitor '{spec}'. Usa: monitors")
        mon = mons[idx]
        if not BATCH_OK and not confirmar(
                f"Trabajar SOLO en el monitor {idx} ({mon['nombre']} {mon['bounds']}). "
                "El resto de pantallas queda libre, sin carteles ni mano.", "control"):
            cancelled("monitor")
        if not DRY:
            MONITOR_F.write_text(str(idx)); PAUSED.unlink(missing_ok=True)
        b = mon["bounds"]; set_mano("senalar", b["x"]+90, b["y"]+110)
        audit("control", "monitor", f"{idx} {mon['nombre']}", "hecho")
        if COMPACT: return L.respuesta_compacta({"ok": True, "cmd": "monitor", "monitor": idx, "mano": mano_activa()})
        return f"OK monitor de trabajo: [{idx}] {mon['nombre']} {b}. Los demas monitores quedan libres."
    if c == "screenshot":
        assert_enabled(); assert_token()
        modo = a[0] if a and a[0] in ("window","monitor","eco","mini","zoom","full") else "window"
        resto = a[1:] if a and a[0] in ("window","monitor","eco","mini","zoom","full") else a
        if not BATCH_OK and not trust_cubre("ver"):
            if not confirmar(f"Capturar pantalla ({modo}) de la zona autorizada", "ver"): cancelled("screenshot")
        idx, mon = monitor_trabajo()[0], monitor_trabajo()[1]
        set_mano("mirar", mon["bounds"]["x"]+90, mon["bounds"]["y"]+110)
        if modo == "monitor":
            spec = resto[0] if resto and not resto[0].endswith(".png") else str(idx)
            mons = monitores(); j = L.resolver_monitor(spec, mons)
            if j != idx: fail(f"Solo se captura el monitor autorizado ({mon['nombre']}), no otro.")
            return shot_eco(mon["bounds"], "monitor", 10**9)
        v = objetivo(); assert_allowed(v["titulo"]); assert_en_monitor(v); r = v["rect"]
        if modo == "eco": return shot_eco(r, "eco", int(CFG["CapturaAnchoEco"]))
        if modo == "mini": return shot_eco(r, "mini", int(CFG["CapturaAnchoMini"]))
        if modo == "zoom":
            if len(resto) < 4: fail("Uso: screenshot zoom x y w h")
            zx, zy, zw, zh = (int(vv) for vv in resto[:4])
            if not L.region_valida(zx, zy, zw, zh, r["w"], r["h"]): fail("Region zoom fuera de la ventana.")
            set_mano("mirar", r["x"]+zx+zw//2, r["y"]+zy+zh//2)
            return shot_eco({"x": r["x"]+zx, "y": r["y"]+zy, "w": zw, "h": zh}, "zoom", int(CFG["CapturaAnchoEco"]))
        return shot_eco(r, "window", 10**9)
    if c in ("click", "move", "drag", "scroll"):
        v = objetivo(); r = v["rect"]; assert_en_monitor(v)
        if c == "drag":
            if len(a) < 4: fail("Uso: drag x1 y1 x2 y2")
            x1, y1, x2, y2 = (int(vv) for vv in a[:4])
            for (x, y) in ((x1, y1), (x2, y2)):
                if not (0 <= x < r["w"] and 0 <= y < r["h"]): fail(f"Arrastre fuera de la ventana: ({x},{y})")
            preparar(f"Arrastrar de ({x1},{y1}) a ({x2},{y2}) en la ventana")
            if DRY: return f"[dry-run] arrastraria ({x1},{y1})->({x2},{y2}) (tu raton se restaura en X11; en Wayland el cursor salta y vuelve no garantizado)"
            set_mano("agarrar", r["x"]+x1, r["y"]+y1)
            def arrastra():
                raton_mover_abs(r["x"]+x1, r["y"]+y1); time.sleep(0.06)
                if ENV in ("wayland", "hyprland"): correr(["ydotool", "click", "0x40"])
                else: correr(["xdotool", "mousedown", "1"])
                for k in range(1, 11):
                    ix = r["x"]+x1+round((x2-x1)*k/10); iy = r["y"]+y1+round((y2-y1)*k/10)
                    raton_mover_abs(ix, iy); set_mano("agarrar", ix, iy); time.sleep(0.025)
                if ENV in ("wayland", "hyprland"): correr(["ydotool", "click", "0x80"])
                else: correr(["xdotool", "mouseup", "1"])
            con_cursor_sistema(arrastra)
            set_mano("abierta", r["x"]+x2, r["y"]+y2)
            audit("control", "drag", f"({x1},{y1})->({x2},{y2})", "hecho")
            return f"OK arrastrar ({x1},{y1})->({x2},{y2})"
        if c == "scroll":
            amt = int(a[0]) if a else -3
            x = int(a[1]) if len(a) >= 3 else r["w"]//2; y = int(a[2]) if len(a) >= 3 else r["h"]//2
            if not (0 <= x < r["w"] and 0 <= y < r["h"]): fail("Punto fuera de la ventana.")
            preparar(f"Desplazar {abs(amt)} pasos en ({x},{y})")
            set_mano("rueda", r["x"]+x, r["y"]+y)
            if DRY: return f"[dry-run] scroll {amt}"
            def rueda():
                raton_mover_abs(r["x"]+x, r["y"]+y)
                if ENV in ("wayland", "hyprland"):
                    exigir("ydotool", "scroll en Wayland")
                    correr(["ydotool", "mousemove", "--wheel", "-y", str(-amt)])
                else:
                    correr(["xdotool", "click", "--repeat", str(abs(amt)), "5" if amt < 0 else "4"])
            con_cursor_sistema(rueda)
            audit("control", "scroll", str(amt), "hecho"); return f"OK scroll {amt}"
        if len(a) < 2: fail(f"Uso: {c} x y [left|right|double|middle]")
        x, y = int(a[0]), int(a[1]); btn = a[2] if len(a) > 2 else "left"
        if not (0 <= x < r["w"] and 0 <= y < r["h"]): fail(f"({x},{y}) esta fuera de la ventana ({r['w']}x{r['h']}).")
        sx, sy = r["x"]+x, r["y"]+y
        preparar("Mover la mano a" if c == "move" else f"Clic {btn} en" + f" ({x},{y}) de la ventana")
        if c == "move":
            set_mano("abierta", sx, sy)
            audit("control", "move", f"({x},{y}) solo-mano", "hecho")
            return f"OK mano a ({x},{y}) (tu raton no se ha movido)"
        if DRY: return f"[dry-run] clic {btn} en pantalla ({sx},{sy})"
        set_mano("senalar", sx, sy); time.sleep(0.12); set_mano("pellizco", sx, sy)
        con_cursor_sistema(lambda: (raton_mover_abs(sx, sy), time.sleep(0.03), raton_clic(btn)))
        set_mano("abierta", sx, sy)
        audit("control", "click", f"{btn} ({x},{y})", "hecho")
        return f"OK clic {btn} en ({x},{y})"
    if c in ("type", "paste", "key"):
        texto = " ".join(a) if c != "key" else "".join(a)
        if not texto: fail(f"Uso: {c} ...")
        v = preparar({"type": f"Escribir el texto:\n\"{texto[:200]}\"",
                      "paste": f"Pegar el texto:\n\"{texto[:200]}\"",
                      "key": f"Pulsar teclas: {texto}"}[c])
        r = v["rect"]; set_mano("teclado", r["x"]+r["w"]//2, r["y"]+r["h"]-40)
        if DRY: return f"[dry-run] {c} {len(texto)} caracteres/teclas"
        if c == "key": teclado_combo(texto)
        elif c == "type": teclado_texto(texto)
        else:
            # Pegar: portapapeles Wayland/X11 si hay herramienta; si no, escribir (dicho).
            if ENV in ("wayland", "hyprland") and shutil.which("wl-copy"):
                subprocess.run(["wl-copy"], input=texto, text=True); teclado_combo("ctrl+v")
            elif ENV == "x11" and shutil.which("xclip"):
                subprocess.run(["xclip", "-selection", "clipboard"], input=texto, text=True)
                teclado_combo("ctrl+v")
            else:
                log("paste sin wl-copy/xclip: se escribe el texto en su lugar")
                teclado_texto(texto)
        audit("control", c, f"{len(texto)} caracteres", "hecho")
        return f"OK {c} ({len(texto)} caracteres)"
    if c == "tree":
        assert_enabled(); assert_token()
        if not BATCH_OK and not trust_cubre("ver"):
            if not confirmar("Leer la informacion de la ventana autorizada (texto)", "ver"): cancelled("tree")
        v = objetivo(); assert_allowed(v["titulo"]); assert_en_monitor(v)
        r = v["rect"]; set_mano("mirar", r["x"]+r["w"]//2, r["y"]+r["h"]//2)
        # Honesto: Wayland no expone arbol UIA como Windows. Se da la ventana en texto.
        linea = f"{v['titulo']}|Ventana|0,0,{r['w']},{r['h']}  (proceso {v['proceso']}, id {v['id']})"
        audit("ver", "tree", v["titulo"], "hecho")
        if COMPACT: return L.respuesta_compacta({"ok": True, "cmd": "tree", "n": 1, "resultados": [linea]})
        return ("Ventana autorizada (en Linux no hay arbol de elementos fiable como en Windows; "
                "usa screenshot eco + click-eco):\n" + linea)
    if c == "click-name":
        fail("click-name necesita arbol de elementos, no disponible de forma fiable en Linux/Wayland. "
             "Usa screenshot eco y click-eco x y.")
    if c in ("click-eco", "move-eco"):
        if len(a) < 2: fail(f"Uso: {c} x y (coordenadas de la captura eco)")
        if not LAST_SHOT.exists(): fail("No hay captura eco previa. Haz antes: screenshot eco")
        meta = json.loads(LAST_SHOT.read_text(encoding="utf-8"))
        conv = L.coordenada_imagen(int(a[0]), int(a[1]), float(meta["escala"]))
        return do_action("click" if c == "click-eco" else "move", [str(conv["x"]), str(conv["y"])])
    if c == "console": return do_console(" ".join(a))
    if c == "open": return do_open(" ".join(a))
    if c == "wait":
        ms = min(int(a[0]) if a else 300, 10000)
        if not DRY: time.sleep(ms/1000)
        return f"OK espera {ms} ms"
    fail(f"Comando desconocido: {c}")

def leer_pasos(src):
    texto = sys.stdin.read() if src == "-" else (Path(src).read_text(encoding="utf-8") if Path(src).exists() else src)
    try: obj = json.loads(texto)
    except Exception as e: fail(f"JSON de pasos no valido: {e}")
    steps = obj.get("steps", obj) if isinstance(obj, dict) else obj
    out = []
    for s in steps:
        paso = {"cmd": str(s.get("cmd", "")).lower(), "args": [str(x) for x in s.get("args", [])]}
        motivo = L.paso_valido(paso)
        if motivo: fail(f"Paso rechazado por esquema: {motivo}")
        out.append(paso)
    return out

def main():
    global BATCH_OK
    log(f"CMD: {CMD} {' '.join(REST)[:200]}{' [dry-run]' if DRY else ''} entorno={ENV}")
    try:
        if CMD == "version": print(f"ManoSegura {VERSION} (Linux, entorno: {ENV})")
        elif CMD == "monitors":
            idx, mon, mons = monitor_trabajo()
            if COMPACT:
                lista = [{"n": i, "nombre": m["nombre"], **m["bounds"], "primario": m["primario"],
                          "trabajo": i == idx} for i, m in enumerate(mons)]
                print(L.respuesta_compacta({"ok": True, "cmd": "monitors", "monitor": idx, "resultados": lista}))
            else:
                for i, m in enumerate(mons):
                    b = m["bounds"]
                    print(f"[{i}] {m['nombre']}  {b['w']}x{b['h']} en {b['x']},{b['y']}  "
                          f"primario={m['primario']}  trabajo={i == idx}  id={m['id']}")
                print("Elige donde trabaja la IA con: monitor <numero|nombre|ventana> (el otro queda libre)")
        elif CMD == "list-windows":
            idx, mon, _ = monitor_trabajo()
            for v in ventanas():
                dentro = L.rect_en_monitor(v["rect"], mon["bounds"])
                print(f"{v['id']}  {v['proceso']}  {v['titulo']}  {v['rect']}  en-monitor-trabajo={dentro}")
        elif CMD == "status":
            idx, mon, _ = monitor_trabajo(); t = get_trust()
            mirando = ""
            if MANO_F.exists():
                try:
                    mo = json.loads(MANO_F.read_text(encoding="utf-8"))
                    mirando = f"\nMirando a: gesto {mo['gesto']} en ({mo['x']},{mo['y']})"
                except Exception: pass
            print(f"ManoSegura {VERSION} Linux ({ENV})\nDesactivada: {DISABLED.exists()}  Pausa: {PAUSED.exists()}\n"
                  f"Nivel maximo: {CFG['NivelMaximo']}  SoloLectura: {CFG['SoloLectura']}\n"
                  f"Sesion: {('nivel '+t['nivel']) if t else 'ninguna (permiso por accion)'}\n"
                  f"Monitor de trabajo: [{idx}] {mon['nombre']} {mon['bounds']} (los demas libres)\n"
                  f"Control total: {total_activo()}  Administrador: {admin_activo()} "
                  f"(solo los activa el dueno: total on / admin on)\n"
                  f"Mano guante con ojos: {mano_activa()}{mirando}")
        elif CMD == "panel":
            # Panel grafico GTK profesional (panel_gtk.py); sin PyGObject/GTK,
            # panel de terminal con el mismo sistema de diseno en texto.
            panel_gtk = Path(__file__).parent / "panel_gtk.py"
            r = subprocess.run([sys.executable, str(panel_gtk)])
            if r.returncode != 0:
                print("Panel grafico no disponible (instala tu python3-gi / python-gobject).")
                print("== ManoSegura - Panel (terminal) ==")
                print("Pausa: 'pause'/'resume'  Panico: 'panic'  Monitor: 'monitor <n>'  Mano: 'mano on|off'")
                main_status = subprocess.run([sys.executable, __file__, "status"], capture_output=True, text=True)
                print(main_status.stdout)
        elif CMD == "pause":
            PAUSED.write_text(time.strftime("%Y-%m-%dT%H:%M:%S")); audit("", "pause", "", "pausada")
            b = monitor_trabajo()[1]["bounds"]; set_mano("espera", b["x"]+90, b["y"]+110)
            print("ManoSegura EN PAUSA (ojos cerrados). Reanuda con: resume")
        elif CMD == "resume": PAUSED.unlink(missing_ok=True); print("ManoSegura reanudada.")
        elif CMD in ("panic", "disable"):
            DISABLED.write_text(time.strftime("%Y-%m-%dT%H:%M:%S")); TRUST.unlink(missing_ok=True)
            MODOS_F.unlink(missing_ok=True)  # panico: fuera control total y administrador
            hide_mano(); audit("", "panico", CMD, "desactivada")
            print("ManoSegura DESACTIVADA (panico). Reactiva con: enable")
        elif CMD == "enable":
            if not DISABLED.exists(): print("Ya estaba activada.")
            else:
                DISABLED.unlink()
                if confirmar("REACTIVAR ManoSegura despues del panico", "control", sin_sesion=True):
                    print("Reactivada.")
                else:
                    DISABLED.write_text(time.strftime("%Y-%m-%dT%H:%M:%S")); print("Sigue desactivada.")
        elif CMD == "token-new":
            import secrets; tok = secrets.token_hex(16); TOKEN_F.write_text(tok)
            audit("", "token-new", "", "generado")
            print(f"Token local guardado en state/token.txt. Activa RequerirToken en config.json.\nToken: {tok}")
        elif CMD == "session-end": TRUST.unlink(missing_ok=True); print("Sesion terminada.")
        elif CMD == "console-list":
            lista = CFG["ConsolaPermitidos"] or L.CONSOLA_DEFECTO
            print("Comandos de consola permitidos (primer token):\n" + ", ".join(lista))
        elif CMD == "check-console":
            cl = L.clasificar_consola(" ".join(REST), CFG["ConsolaPermitidos"],
                                       CFG["ConsolaPermitidosAdmin"], admin_activo(), total_activo())
            print(f"{cl['clase'].upper()}: {' '.join(REST)}" + (f" - {cl['motivo']}" if cl["motivo"] else ""))
        elif CMD == "check-title":
            t = " ".join(REST); print(f"BLOQUEADA: {t}" if BLOQUEADAS.search(t) else f"permitida: {t}")
        elif CMD == "mano":
            que = REST[0].lower() if REST else "status"
            if que == "off": MANO_OFF.write_text("off"); hide_mano(); print("Mano guante apagada.")
            elif que == "on": MANO_OFF.unlink(missing_ok=True); ensure_overlay(); print("Mano guante encendida.")
            elif que in ("ojos-off", "ojos-on"):
                print(f"Ojos {'apagados' if que == 'ojos-off' else 'encendidos'}: pon OjosIA="
                      f"{'false' if que == 'ojos-off' else 'true'} en config.json (permanente).")
            else: print(f"Mano guante: activa={mano_activa()} ojos={CFG['OjosIA']} tamano={CFG['ManoTamano']} "
                        f"opacidad={CFG['ManoOpacidad']} (sigue desde arriba, sin tapar el punto)")
        elif CMD == "total":
            que = REST[0].lower() if REST else "status"
            if que == "on":
                minutos = int(REST[1]) if len(REST) > 1 and REST[1].isdigit() else int(CFG["TotalMinutos"])
                aviso = ("ACTIVAR CONTROL TOTAL: la IA podra trabajar en cualquier ventana y monitor, "
                         "abrir aplicaciones y usar consola amplia durante "
                         f"{minutos} min. Siguen prohibidos: contrasenas, login y pagos; "
                         "los destructivos pediran tu confirmacion expresa. Pausa y panico cortan igual.")
                if DRY:
                    print(f"[dry-run] pediria confirmacion del dueno: {aviso}")
                    print("[dry-run] sin esa confirmacion NO hay control total.")
                elif confirmar(aviso, "control", sin_sesion=True):
                    guardar_modos(total_hasta=time.time() + minutos * 60)
                    audit("control", "total-on", f"{minutos} min", "activado por el dueno")
                    print(f"CONTROL TOTAL activo {minutos} min (apagar: total off; panico lo corta).")
                else:
                    audit("control", "total-on", "", "cancelado"); print("Control total NO activado.")
            elif que == "off":
                guardar_modos(total_hasta=0); audit("control", "total-off", "", "apagado")
                print("Control total apagado: vuelta a una ventana en un monitor.")
            else:
                print(f"Control total: {total_activo()} (apagado por defecto; lo activa el dueno con: total on [minutos])")
        elif CMD == "admin":
            que = REST[0].lower() if REST else "status"
            if que == "on":
                minutos = int(REST[1]) if len(REST) > 1 and REST[1].isdigit() else int(CFG["AdminMinutos"])
                if DRY:
                    print("[dry-run] saldria el aviso del sistema (pkexec/polkit o sudo en terminal) "
                          "para que TU escribas tu contrasena. ManoSegura nunca la ve ni la guarda.")
                    print("[dry-run] sin ese aviso aceptado NO hay administrador.")
                else:
                    ok = False
                    if shutil.which("pkexec"):
                        # Aviso grafico de contrasena del sistema (polkit). Sin argumentos con contrasena.
                        ok = subprocess.run(["pkexec", "/bin/true"]).returncode == 0
                    elif shutil.which("sudo") and sys.stdin.isatty():
                        print("Escribe tu contrasena en el aviso de sudo de esta terminal:")
                        ok = subprocess.run(["sudo", "-v"]).returncode == 0
                    else:
                        fail("Sin pkexec ni sudo interactivo. En TitanOS/Hyprland instala tu un agente "
                             "polkit y polkit: sudo pacman -S polkit (y tu agente, p. ej. hyprpolkitagent) | "
                             "Debian/Ubuntu: sudo apt install policykit-1. ManoSegura no instala nada solo.")
                    if ok:
                        guardar_modos(admin_hasta=time.time() + minutos * 60)
                        audit("consola", "admin-on", f"{minutos} min", "activado por el dueno")
                        print(f"ADMINISTRADOR activo {minutos} min. Comandos con sudo solo en este modo; "
                              "apagar: admin off; panico lo corta.")
                    else:
                        audit("consola", "admin-on", "", "rechazado en el aviso del sistema")
                        print("Administrador NO activado (aviso rechazado o cancelado). Sigues en modo normal.")
            elif que == "off":
                guardar_modos(admin_hasta=0); audit("consola", "admin-off", "", "apagado")
                print("Administrador apagado: vuelta a modo normal.")
            else:
                print(f"Administrador: {admin_activo()} (apagado por defecto; lo activa el dueno con: admin on [minutos])")
        elif CMD == "batch":
            if not REST: fail("Uso: batch <steps.json> [--compact]")
            steps = leer_pasos(" ".join(REST))
            lote = L.lote_valido(steps)
            if lote["motivo"]: fail(lote["motivo"])
            assert_enabled(); assert_token()
            nivel_batch = "ver"
            for s in steps:
                n = assert_nivel(s["cmd"])
                if s["cmd"] == "console":
                    cl = L.clasificar_consola(" ".join(s["args"]), CFG["ConsolaPermitidos"],
                                               CFG["ConsolaPermitidosAdmin"], admin_activo(), total_activo())
                    if cl["clase"] != "permitido":
                        fail(f"Paso de consola rechazado en lote ({cl['clase']}): {cl['motivo']} "
                             "Los destructivos van de uno en uno con confirmacion expresa.")
                if L.nivel_valor(n) > L.nivel_valor(nivel_batch): nivel_batch = n
            resumen = "\n".join(f"{i+1}. {s['cmd']} {' '.join(s['args'])[:120]}" for i, s in enumerate(steps))
            if not confirmar(f"Ejecutar {len(steps)} pasos (nivel maximo: {nivel_batch}):\n{resumen}", nivel_batch):
                cancelled("batch")
            BATCH_OK = True; resultados = []
            for i, s in enumerate(steps):
                assert_enabled(); salida = do_action(s["cmd"], s["args"])
                if COMPACT: resultados.append(salida)
                else: print(f"[{i+1}/{len(steps)}] {salida}")
            audit(nivel_batch, "batch", f"{len(steps)} pasos", "hecho")
            print(L.respuesta_compacta({"ok": True, "cmd": "batch", "n": len(steps), "resultados": resultados})
                  if COMPACT else f"OK batch ({len(steps)} pasos)")
        elif CMD in L.COMANDOS_PASO or CMD == "monitor":
            print(do_action(CMD, REST))
        else:
            print(__doc__)
            print("Comandos: panel status monitors monitor list-windows focus screenshot eco|mini|zoom|monitor "
                  "tree click move drag scroll type paste key console console-list check-console batch "
                  "pause resume panic enable disable mano token-new session-end check-title version total admin open")
            print("Opciones: --dry-run --compact --token X")
    except ManoError as e:
        print(f"ERROR: {e}"); return e.code
    return 0

if __name__ == "__main__":
    sys.exit(main())
