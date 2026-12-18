"""ManoSegura - logica pura compartida (sin escritorio): niveles, gestos,
confinamiento a monitor, coordenadas, lista blanca de consola, respuestas
compactas. Espejo de ManoSegura.Logica.ps1; comprobable con tests."""
import hashlib, json, re

NIVELES = {"ver": 1, "control": 2, "consola": 3}
COMANDOS_PASO = ["focus","screenshot","click","move","drag","type","paste","key",
                 "scroll","wait","console","tree","click-name","click-eco","move-eco","monitor","open"]
GESTOS = ["abierta","senalar","pellizco","agarrar","rueda","teclado","mirar","espera","oculta"]
CONSOLA_DEFECTO = """dir echo whoami hostname ipconfig ping ver date time where type findstr
git dotnet cargo rustc npm npx node python py pip java mvn gradle ls cat pwd id uname
get-childitem get-content get-process get-service get-date get-location test-path
select-string measure-object get-command get-help get-computerinfo systeminfo tasklist
ps df free uptime head tail grep wc which""".split()
CONSOLA_BLOQUEO = [r"(?i)\bformat\s+[a-z]:", r"(?i)\bdel\s+/[sq]", r"(?i)\brmdir\s+/s",
  r"(?i)remove-item.*-recurse", r"(?i)\bshutdown\b", r"(?i)restart-computer",
  r"(?i)stop-computer", r"(?i)\bdiskpart\b", r"(?i)reg\s+delete", r"(?i)vssadmin\s+delete",
  r"(?i)\bbcdedit\b", r"(?i)net\s+user", r"(?i)invoke-expression", r"(?i)\biex\b",
  r"(?i)-encodedcommand", r"(?i)downloadstring", r"(?i)invoke-webrequest",
  r"(?i)invoke-restmethod", r"(?i)\bcurl\b.*\|", r"(?i)\bwget\b.*\|",
  r"(?i)start-process.*-verb\s+runas", r"(?i)set-executionpolicy", r"(?i)disable.*defender",
  r"(?i)clear-recyclebin", r"(?i)\bcipher\s+/w", r"(?i)takeown\b", r"(?i)icacls\b.*grant",
  r"(?i)\brm\s+-[a-z]*r[a-z]*f", r"(?i)\bmkfs\b", r"(?i)\bdd\s+if=", r"(?i)\bpoweroff\b",
  r"(?i)\breboot\b", r"(?i)systemctl\s+(poweroff|reboot|halt)", r"(?i)\bsudo\b"]

def nivel_valor(n): return NIVELES.get(str(n).lower(), 0)
def nivel_comando(cmd):
    c = str(cmd).lower()
    if c in ("screenshot","tree","list-windows","monitors","status"): return "ver"
    if c == "console": return "consola"
    if c in ("focus","click","move","drag","type","paste","key","scroll",
             "click-name","click-eco","move-eco","monitor","open"): return "control"
    return ""
def nivel_permitido(exigido, maximo, solo_lectura):
    if not exigido: return True
    if solo_lectura and exigido != "ver": return False
    return nivel_valor(exigido) <= nivel_valor(maximo)

def gesto_accion(cmd):
    c = str(cmd).lower()
    if c in ("move","move-eco"): return "abierta"
    if c == "focus": return "senalar"
    if c in ("click","click-name","click-eco"): return "pellizco"
    if c == "drag": return "agarrar"
    if c == "scroll": return "rueda"
    if c in ("type","paste","key","console"): return "teclado"
    if c in ("screenshot","tree","monitors","list-windows","status"): return "mirar"
    if c in ("wait","confirm","consentimiento","pause"): return "espera"
    return "abierta"

def punto_en_rect(x, y, r):
    return r["x"] <= x < r["x"]+r["w"] and r["y"] <= y < r["y"]+r["h"]
def rect_en_monitor(r, m):
    return (r["x"] >= m["x"] and r["y"] >= m["y"] and
            r["x"]+r["w"] <= m["x"]+m["w"] and r["y"]+r["h"] <= m["y"]+m["h"])
def monitor_de_rect(r, monitores):
    cx, cy = r["x"]+r["w"]//2, r["y"]+r["h"]//2
    for i, m in enumerate(monitores):
        if punto_en_rect(cx, cy, m["bounds"]): return i
    return -1
def ventana_a_pantalla(x, y, r): return {"x": r["x"]+x, "y": r["y"]+y}
def pantalla_a_monitor(x, y, m): return {"x": x-m["x"], "y": y-m["y"]}
def resolver_monitor(spec, monitores):
    if not monitores: return -1
    s = str(spec).strip().lower()
    if s in ("", "primary", "principal"):
        for i, m in enumerate(monitores):
            if m.get("primario"): return i
        return 0
    if s.isdigit():
        i = int(s); return i if i < len(monitores) else -1
    for i, m in enumerate(monitores):
        if str(m.get("nombre","")).lower() == s: return i
    for i, m in enumerate(monitores):
        if s in (str(m.get("nombre",""))+" "+str(m.get("id",""))).lower(): return i
    return -1

def escala_captura(ancho, max_ancho):
    if ancho <= 0 or max_ancho <= 0 or ancho <= max_ancho: return 1.0
    return round(max_ancho/ancho, 4)
def coordenada_imagen(x, y, escala):
    e = escala if escala > 0 else 1.0
    return {"x": round(x/e), "y": round(y/e)}
def region_valida(x, y, w, h, ancho, alto):
    return x >= 0 and y >= 0 and w > 0 and h > 0 and x+w <= ancho and y+h <= alto
def hash_bytes(b): return hashlib.sha256(b).hexdigest()
def ahorro_pct(eco, full):
    if full <= 0: return 0
    return max(0, min(100, round(100*(1-eco/full))))

def _entero(s): return bool(re.fullmatch(r"-?\d+", str(s)))
def paso_valido(paso):
    c = str(paso.get("cmd","")).lower(); a = [str(x) for x in paso.get("args",[])]
    if c not in COMANDOS_PASO: return f"Paso no permitido: '{c}'"
    if c == "focus" and (not a or not a[0]): return "focus necesita titulo o id"
    if c in ("click","move","click-eco","move-eco"):
        if len(a) < 2 or not _entero(a[0]) or not _entero(a[1]): return f"{c} necesita x y enteros"
        if c == "click" and len(a) > 2 and a[2] not in ("left","right","double","middle"):
            return f"boton de clic no valido: {a[2]}"
    if c == "drag" and (len(a) < 4 or not all(_entero(v) for v in a[:4])):
        return "drag necesita x1 y1 x2 y2 enteros"
    if c == "type" and not " ".join(a): return "type necesita texto"
    if c == "paste" and not " ".join(a): return "paste necesita texto"
    if c == "key" and not "".join(a): return "key necesita una combinacion"
    if c == "scroll" and a and not _entero(a[0]): return "scroll necesita pasos enteros"
    if c == "console" and not " ".join(a): return "console necesita un comando"
    if c == "screenshot":
        if a and a[0] not in ("window","monitor","eco","mini","zoom","full") and not re.search(r"\.(png|jpg)$", a[0]):
            return f"screenshot: modo no valido: {a[0]}"
        if a and a[0] == "zoom" and len(a) < 5: return "screenshot zoom necesita x y w h"
    if c == "click-name" and not " ".join(a): return "click-name necesita el nombre del elemento"
    if c == "open" and not " ".join(a): return "open necesita la aplicacion (solo en modo control total)"
    if c == "monitor" and (not a or not a[0]): return "monitor necesita numero, nombre o ventana"
    return None

def lote_valido(steps):
    steps = list(steps)
    if not steps: return {"motivo": "Lote vacio", "nivel_max": "", "n": 0}
    if len(steps) > 50: return {"motivo": "Maximo 50 pasos por lote", "nivel_max": "", "n": len(steps)}
    nivel_max = "ver"
    for s in steps:
        motivo = paso_valido(s)
        if motivo: return {"motivo": motivo, "nivel_max": "", "n": len(steps)}
        n = nivel_comando(s.get("cmd",""))
        if n and nivel_valor(n) > nivel_valor(nivel_max): nivel_max = n
    return {"motivo": None, "nivel_max": nivel_max, "n": len(steps)}

def comando_consola(comando, permitidos=None):
    cmd = str(comando).strip()
    if not cmd: return "Comando vacio"
    if "`" in cmd or "$" in cmd: return "Bloqueado: el comando contiene ` o $ (expansion no permitida)"
    for patron in CONSOLA_BLOQUEO:
        if re.search(patron, cmd): return f"Bloqueado por seguridad (patron destructivo): {comando}"
    if re.search(r"[;&|]", cmd):
        for parte in re.split(r"[;&|]+", cmd):
            p = parte.strip()
            if not p: continue
            r = comando_consola(p, permitidos)
            if r: return r
        return None
    primero = re.sub(r"\.exe$", "", cmd.split()[0].lower())
    lista = [str(x).lower() for x in permitidos] if permitidos else CONSOLA_DEFECTO
    if primero not in lista:
        return f"Comando no esta en la lista blanca: '{primero}'. Anadelo en config.json (ConsolaPermitidos) si confias en el."
    return None

def respuesta_compacta(datos):
    claves = ("ok","cmd","n","sin_cambios","ruta","w","h","orig_w","orig_h","escala",
              "bytes","ahorro_pct","monitor","gesto","mano","ambito","admin","total","error","resultados")
    return json.dumps({k: datos[k] for k in claves if k in datos and datos[k] is not None},
                      ensure_ascii=False, separators=(",", ":"))

# ---------- 2.3: sistema de diseno (estados semanticos e iconos del panel) ----------
PALETA = {"fondo": "#0E131A", "tarjeta": "#18212D", "borde": "#263445",
          "acento": "#3DDC97", "texto": "#EBF0F5", "suave": "#96A3B2",
          "verde": "#3DDC97", "ambar": "#FFC440", "rojo": "#EB5050", "gris": "#7A8794"}

def estado_visual(situacion):
    """Situacion general -> texto ES/EN, color semantico e icono (panel)."""
    tabla = {
        "activa":      ("ACTIVA", "ACTIVE", "verde", "●"),
        "pausa":       ("EN PAUSA", "PAUSED", "ambar", "❚❚"),
        "espera":      ("ESPERANDO PERMISO", "WAITING FOR PERMISSION", "ambar", "✋"),
        "desactivada": ("DESACTIVADA", "DISABLED", "rojo", "⛔"),
    }
    texto, texto_en, color, icono = tabla.get(str(situacion).lower(),
                                              ("INACTIVA", "INACTIVE", "gris", "○"))
    return {"texto": texto, "texto_en": texto_en, "color": color, "icono": icono}

def icono_accion(accion):
    """Icono por tipo de accion para el registro reciente del panel."""
    a = str(accion).lower()
    if a in ("click", "click-name", "click-eco", "drag", "move", "move-eco", "scroll"): return "🖱"
    if a in ("type", "paste", "key"): return "⌨"
    if a in ("screenshot", "tree", "focus"): return "👀"
    if a == "console": return "▸_"
    if a == "monitor": return "🖥"
    if a == "batch": return "≣"
    if a == "panico": return "⛔"
    if a == "pause": return "❚❚"
    return "·"

# ---------- 2.4: control total + administrador (solo los activa el dueno) ----------
# Ambitos: "ventana" (confinado, por defecto) y "total" (todo el equipo, opt-in
# del dueno con caducidad). Administrador es ortogonal: privilegio del SO via
# UAC (Windows) o pkexec/sudo (Linux); la contrasena la escribe SIEMPRE el
# usuario en el aviso del sistema, ManoSegura nunca la ve ni la guarda.
AMBITOS = ("ventana", "total")
CONSOLA_ADMIN_DEFECTO = """systemctl journalctl pacman apt dnf ip ss lsblk blkid
mount umount modprobe sysctl service sc netsh dism sfc chkdsk defrag
get-service get-process get-eventlog get-disk get-volume get-netadapter""".split()
# Catastroficos: bloqueados SIEMPRE, ni con administrador ni en modo total.
CONSOLA_CATASTROFICO = [r"(?i)\bformat\s+[a-z]:", r"(?i)\bmkfs\b", r"(?i)\bdd\s+if=",
  r"(?i)\brm\s+-[a-z]*r[a-z]*f\s+/(\s|$)", r"(?i)\bdiskpart\b", r"(?i)vssadmin\s+delete",
  r"(?i)\bbcdedit\b", r"(?i)disable.*defender", r"(?i)\bcipher\s+/w"]
# Destructivos: solo con confirmacion expresa del dueno accion a accion.
CONSOLA_CONFIRMAR = [r"(?i)\brm\b", r"(?i)\bdel\b", r"(?i)remove-item", r"(?i)\brmdir\b",
  r"(?i)\bshutdown\b", r"(?i)\breboot\b", r"(?i)\bpoweroff\b", r"(?i)restart-computer",
  r"(?i)stop-computer", r"(?i)systemctl\s+(stop|disable|mask|poweroff|reboot|halt)",
  r"(?i)\bkill\b", r"(?i)stop-process", r"(?i)taskkill", r"(?i)\breg\s+(delete|add)",
  r"(?i)net\s+user", r"(?i)\bchmod\b", r"(?i)\bchown\b", r"(?i)pacman\s+-R",
  r"(?i)apt\s+(remove|purge)", r"(?i)set-executionpolicy", r"(?i)takeown\b", r"(?i)icacls\b"]

def modo_activo(hasta, ahora):
    """Un modo (total/admin) solo vale hasta su caducidad; sin fecha = apagado."""
    try: return float(hasta) > float(ahora)
    except (TypeError, ValueError): return False

def ambito_permite(cmd, total_activo):
    """Que exige cada comando segun el ambito. Devuelve None o el motivo."""
    c = str(cmd).lower()
    if c == "open" and not total_activo:
        return "Abrir aplicaciones exige el modo CONTROL TOTAL activado por el dueno (total on)."
    return None

def clasificar_consola(comando, permitidos=None, permitidos_admin=None,
                       admin_activo=False, total_activo=False):
    """Clasifica un comando: {clase: permitido|confirmar|bloqueado, motivo, sudo, comando}.
    - sudo/pkexec al principio solo si el modo administrador esta activo; el
      resto se valida contra la lista blanca normal + la de administrador.
    - Catastroficos bloqueados siempre; destructivos = confirmar expresa.
    - Sin administrador, sudo esta bloqueado (la IA nunca pide contrasenas)."""
    cmd = str(comando).strip()
    if not cmd: return {"clase": "bloqueado", "motivo": "Comando vacio", "sudo": False, "comando": cmd}
    if "`" in cmd or "$" in cmd:
        return {"clase": "bloqueado", "motivo": "Bloqueado: contiene ` o $ (expansion no permitida)",
                "sudo": False, "comando": cmd}
    sudo = False
    m = re.match(r"(?i)^(sudo|pkexec)\s+(.*)$", cmd)
    if m:
        if not admin_activo:
            return {"clase": "bloqueado", "sudo": True, "comando": cmd,
                    "motivo": "sudo exige el modo ADMINISTRADOR activado por el dueno "
                              "(admin on: sale el aviso del sistema y el escribe su contrasena)."}
        sudo, cmd = True, m.group(2).strip()
        if not cmd:
            return {"clase": "bloqueado", "motivo": "sudo sin comando", "sudo": True, "comando": cmd}
    for patron in CONSOLA_CATASTROFICO:
        if re.search(patron, cmd):
            return {"clase": "bloqueado", "sudo": sudo, "comando": cmd,
                    "motivo": f"Bloqueado siempre (catastrofico, ni con administrador): {comando}"}
    if re.search(r"[;&|]", cmd):
        clase = "permitido"
        for parte in re.split(r"[;&|]+", cmd):
            if not parte.strip(): continue
            r = clasificar_consola(parte, permitidos, permitidos_admin, admin_activo, total_activo)
            if r["clase"] == "bloqueado": return {**r, "sudo": sudo or r["sudo"]}
            if r["clase"] == "confirmar": clase = "confirmar"
        return {"clase": clase, "motivo": None, "sudo": sudo, "comando": cmd}
    primero = re.sub(r"\.exe$", "", cmd.split()[0].lower())
    lista = [str(x).lower() for x in permitidos] if permitidos else list(CONSOLA_DEFECTO)
    if admin_activo or total_activo:
        extra = [str(x).lower() for x in permitidos_admin] if permitidos_admin else CONSOLA_ADMIN_DEFECTO
        lista = lista + extra
    # Los destructivos conocidos no necesitan estar en la lista blanca: pasan a
    # "confirmar" para que el dueno decida accion a accion (nunca auto).
    for patron in CONSOLA_CONFIRMAR:
        if re.search(patron, cmd):
            return {"clase": "confirmar", "sudo": sudo, "comando": cmd,
                    "motivo": "Comando destructivo: confirmacion expresa del dueno, accion a accion."}
    if primero not in lista:
        return {"clase": "bloqueado", "sudo": sudo, "comando": cmd,
                "motivo": f"Comando no esta en la lista blanca: '{primero}'. "
                          "Anadelo en config.json (ConsolaPermitidos / ConsolaPermitidosAdmin)."}
    return {"clase": "permitido", "motivo": None, "sudo": sudo, "comando": cmd}
