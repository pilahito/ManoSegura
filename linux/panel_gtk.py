#!/usr/bin/env python3
"""Panel del dueno de ManoSegura en Linux (GTK3, acabado profesional 2.4).

Mismo sistema de diseno que el panel de Windows: paleta oscura propia,
tarjetas redondeadas (CSS GTK), estados semanticos verde/ambar/rojo/gris,
iconos por accion. Lee el estado de ../state y ../logs; los botones escriben
los mismos flags que los comandos (pause/panic/enable), con confirmacion en
lo peligroso. Sin PyGObject, manosegura.py degrada al panel de terminal.
"""
import json, subprocess, sys
from pathlib import Path
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib
from logica import PALETA, estado_visual, icono_accion

ROOT = Path(__file__).resolve().parent.parent
STATE, LOGS, SHOTS = ROOT / "state", ROOT / "logs", ROOT / "shots"
PAUSED, DISABLED = STATE / "paused.flag", STATE / "disabled.flag"
MODOS = STATE / "modos.json"
TRUST, MANO_F, AUDIT = STATE / "trust.json", STATE / "mano.json", LOGS / "auditoria.jsonl"

CSS = f"""
window {{ background-color: {PALETA['fondo']}; color: {PALETA['texto']};
  font-family: "Segoe UI", "Noto Sans", sans-serif; }}
.marca {{ color: {PALETA['acento']}; font-size: 26px; font-weight: bold; }}
.lema {{ color: {PALETA['suave']}; font-size: 11px; }}
.tarjeta {{ background-color: {PALETA['tarjeta']}; border: 1px solid {PALETA['borde']};
  border-radius: 14px; padding: 12px 14px; }}
.card-t {{ color: {PALETA['suave']}; font-size: 10px; font-weight: bold; }}
.card-v {{ font-size: 15px; font-weight: bold; }}
.card-s {{ color: {PALETA['suave']}; font-size: 11px; }}
.pastilla {{ border-radius: 17px; padding: 7px 16px; font-weight: bold; color: #000; }}
.verde {{ background-color: {PALETA['verde']}; }} .ambar {{ background-color: {PALETA['ambar']}; }}
.rojo {{ background-color: {PALETA['rojo']}; }} .gris {{ background-color: {PALETA['gris']}; }}
button.principal {{ border-radius: 12px; padding: 14px 10px; font-weight: bold;
  color: #000; border: none; font-size: 13px; }}
button:focus {{ outline: 2px solid {PALETA['acento']}; }}
.registro {{ font-family: monospace; font-size: 11px; }}
"""

def leer_json(p):
    try: return json.loads(p.read_text(encoding="utf-8"))
    except Exception: return None

class Panel(Gtk.Window):
    def __init__(self):
        super().__init__(title="ManoSegura - Panel")
        self.set_default_size(980, 700); self.set_size_request(880, 620)
        prov = Gtk.CssProvider(); prov.load_from_data(CSS.encode())
        Gtk.StyleContext.add_provider_for_screen(
            self.get_screen(), prov, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        caja = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        caja.set_border_width(24); self.add(caja)
        cab = Gtk.Box(spacing=12)
        izq = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        marca = Gtk.Label(label="🖐 ManoSegura", xalign=0); marca.get_style_context().add_class("marca")
        lema = Gtk.Label(label="Una ventana. Un monitor. Tu permiso. Pocos tokens. / "
                               "One window. One monitor. Your permission. Few tokens.", xalign=0)
        lema.get_style_context().add_class("lema")
        izq.pack_start(marca, False, False, 0); izq.pack_start(lema, False, False, 0)
        cab.pack_start(izq, True, True, 0)
        self.pastilla = Gtk.Label(label="● ACTIVA"); self.pastilla.get_style_context().add_class("pastilla")
        cab.pack_end(self.pastilla, False, False, 0)
        caja.pack_start(cab, False, False, 0)
        self.tarjetas = {}
        fila1 = Gtk.Box(spacing=14); fila2 = Gtk.Box(spacing=14)
        for fila, claves in ((fila1, [("monitor", "🖥 MONITOR DE TRABAJO / WORK MONITOR"),
                                      ("ventana", "▦ VENTANA AUTORIZADA / AUTHORIZED WINDOW"),
                                      ("sesion", "🔒 NIVEL Y SESION / LEVEL & SESSION")]),
                             (fila2, [("mano", "👀 MANO Y OJOS DE LA IA / AI HAND & EYES"),
                                      ("ahorro", "◐ AHORRO DE TOKENS / TOKEN SAVINGS"),
                                      ("vista", "LO QUE VE LA IA / WHAT THE AI SEES")])):
            for clave, titulo in claves:
                card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
                card.get_style_context().add_class("tarjeta")
                t = Gtk.Label(label=titulo, xalign=0); t.get_style_context().add_class("card-t")
                v = Gtk.Label(label="—", xalign=0); v.get_style_context().add_class("card-v")
                s = Gtk.Label(label="", xalign=0); s.get_style_context().add_class("card-s")
                card.pack_start(t, False, False, 0); card.pack_start(v, False, False, 0)
                card.pack_start(s, False, False, 0)
                self.tarjetas[clave] = (v, s)
                fila.pack_start(card, True, True, 0)
            caja.pack_start(fila, False, False, 0)
        reg_t = Gtk.Label(label="REGISTRO RECIENTE / RECENT ACTIVITY", xalign=0)
        reg_t.get_style_context().add_class("card-t"); caja.pack_start(reg_t, False, False, 0)
        scroll = Gtk.ScrolledWindow(); scroll.set_min_content_height(150)
        self.registro = Gtk.Label(label="", xalign=0, yalign=0)
        self.registro.get_style_context().add_class("registro")
        scroll.add(self.registro); caja.pack_start(scroll, True, True, 0)
        # 2.4: interruptores del dueno - control total y administrador (sudo).
        # Activarlos llama a la CLI, que pide confirmacion expresa y, en
        # administrador, el aviso de contrasena del sistema (pkexec/sudo).
        # La contrasena la escribe el usuario en ese aviso, nunca en el panel.
        modos = Gtk.Box(spacing=14)
        self.chk_total = Gtk.CheckButton(label="🌐 Control total / Full control")
        self.chk_admin = Gtk.CheckButton(label="🛡 Administrador / Administrator (sudo)")
        self.chk_total.connect("toggled", self._total)
        self.chk_admin.connect("toggled", self._admin)
        self.lbl_modos = Gtk.Label(label="", xalign=0)
        self.lbl_modos.get_style_context().add_class("lema")
        modos.pack_start(self.chk_total, False, False, 0)
        modos.pack_start(self.chk_admin, False, False, 0)
        modos.pack_start(self.lbl_modos, True, True, 0)
        caja.pack_start(modos, False, False, 0)
        botones = Gtk.Box(spacing=14)
        self.btn_pausa = self._boton("❚❚ Pausar / Pause", "ambar", self._pausa)
        for txt, clase, fn in (("⛔ PANICO / PANIC", "rojo", self._panico),
                               ("Cerrar sesion / End session", "gris", self._sesion),
                               ("● Reactivar / Re-enable", "verde", self._reactivar)):
            botones.pack_start(self._boton(txt, clase, fn), True, True, 0)
        botones.pack_start(self.btn_pausa, True, True, 0)
        caja.pack_start(botones, False, False, 0)
        pie = Gtk.Label(label="Todo ocurre en tu PC: sin nube, sin cuentas. / Everything stays on your PC.",
                        xalign=0)
        pie.get_style_context().add_class("lema"); caja.pack_start(pie, False, False, 0)
        self.connect("destroy", Gtk.main_quit)
        GLib.timeout_add(1000, self.refrescar); self.refrescar()
    def _boton(self, txt, clase, fn):
        b = Gtk.Button(label=txt)
        b.get_style_context().add_class("principal"); b.get_style_context().add_class(clase)
        b.connect("clicked", fn); return b
    def _confirmar(self, texto):
        d = Gtk.MessageDialog(parent=self, flags=0, type=Gtk.MessageType.WARNING,
                              buttons=Gtk.ButtonsType.YES_NO, text=texto)
        r = d.run(); d.destroy(); return r == Gtk.ResponseType.YES
    def _cli(self, *args):
        subprocess.run([sys.executable, str(Path(__file__).parent / "manosegura.py"), *args])
        self.refrescar()
    def _total(self, b):
        if getattr(self, "_refrescando", False): return
        self._cli("total", "on" if b.get_active() else "off")
    def _admin(self, b):
        if getattr(self, "_refrescando", False): return
        self._cli("admin", "on" if b.get_active() else "off")
    def _pausa(self, _b):
        if PAUSED.exists(): PAUSED.unlink(missing_ok=True)
        else: STATE.mkdir(exist_ok=True); PAUSED.write_text("pausa")
        self.refrescar()
    def _panico(self, _b):
        if self._confirmar("Desactivar ManoSegura al instante y cancelar todo?\n"
                           "Disable ManoSegura immediately and cancel everything?"):
            STATE.mkdir(exist_ok=True); DISABLED.write_text("panico"); TRUST.unlink(missing_ok=True); MODOS.unlink(missing_ok=True)
        self.refrescar()
    def _sesion(self, _b):
        if self._confirmar("Cerrar la sesion de confianza? La IA volvera a pedir permiso por accion.\n"
                           "End the trust session? The AI will ask permission per action again."):
            TRUST.unlink(missing_ok=True)
        self.refrescar()
    def _reactivar(self, _b):
        DISABLED.unlink(missing_ok=True); PAUSED.unlink(missing_ok=True); self.refrescar()
    def refrescar(self):
        sit = "desactivada" if DISABLED.exists() else "pausa" if PAUSED.exists() else "activa"
        ev = estado_visual(sit)
        ctx = self.pastilla.get_style_context()
        for c in ("verde", "ambar", "rojo", "gris"): ctx.remove_class(c)
        ctx.add_class(ev["color"]); self.pastilla.set_text(f"{ev['icono']} {ev['texto']}")
        self.btn_pausa.set_label("▶ Reanudar / Resume" if PAUSED.exists() else "❚❚ Pausar / Pause")
        import time as _time
        m = leer_json(MODOS) or {}
        total = (m.get("total_hasta") or 0) > _time.time()
        admin = (m.get("admin_hasta") or 0) > _time.time()
        self._refrescando = True
        self.chk_total.set_active(total); self.chk_admin.set_active(admin)
        self._refrescando = False
        self.lbl_modos.set_text(
            ("CONTROL TOTAL " if total else "") + ("ADMINISTRADOR" if admin else "")
            or "Confinado a una ventana y un monitor")
        t = leer_json(TRUST); mo = leer_json(MANO_F)
        self.tarjetas["sesion"][0].set_text("Sesion de confianza" if t else "Sin sesion")
        self.tarjetas["sesion"][1].set_text(
            f"nivel {t.get('nivel')} hasta {t.get('hasta')}" if t else "Permiso por accion")
        self.tarjetas["mano"][0].set_text("Mano visible" if mo and mo.get("visible") else "Mano en espera")
        self.tarjetas["mano"][1].set_text(
            f"Mirando a: {mo.get('gesto')} en ({mo.get('x')},{mo.get('y')})" if mo else "Sin mirar ahora")
        ultima = leer_json(STATE / "last-shot.json")
        self.tarjetas["ahorro"][0].set_text(
            f"Ultima captura: {ultima.get('bytes')} bytes" if ultima else "Sin capturas aun")
        self.tarjetas["ahorro"][1].set_text(
            f"Modo {ultima.get('modo')} - ahorro {ultima.get('ahorro_pct')}%" if ultima
            else "Capturas eco, mini, zoom y sin-cambios")
        self.tarjetas["monitor"][0].set_text("Ver: comandos monitors / monitor <n>")
        self.tarjetas["monitor"][1].set_text("El otro monitor queda libre para ti")
        self.tarjetas["ventana"][0].set_text("Ver: comando focus")
        self.tarjetas["ventana"][1].set_text("Solo esta ventana recibe acciones")
        img = SHOTS / "latest.jpg"
        self.tarjetas["vista"][0].set_text("latest.jpg" if img.exists() else "Sin captura")
        self.tarjetas["vista"][1].set_text(str(img) if img.exists() else "Aun no ha mirado")
        if AUDIT.exists():
            lineas = []
            for ln in AUDIT.read_text(encoding="utf-8").splitlines()[-12:]:
                try:
                    o = json.loads(ln)
                    lineas.append(f"{o.get('hora')}  {icono_accion(o.get('accion',''))} "
                                  f"[{o.get('nivel')}] {o.get('accion')} - {o.get('detalle')} -> {o.get('resultado')}")
                except Exception: lineas.append(ln)
            self.registro.set_text("\n".join(lineas))
        return True

if __name__ == "__main__":
    Panel().show_all()
    Gtk.main()
