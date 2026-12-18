#!/usr/bin/env python3
"""Overlay de la mano guante con ojos (Linux, GTK3).

Ventana transparente, click-through (region de entrada vacia), sin foco,
siempre encima, colocada DESDE ARRIBA del punto de accion: ojos+mano por
encima, pupilas mirando hacia abajo al punto exacto, sin tapar el elemento.
Lee ../state/mano.json cada 50 ms. En Hyprland conviene ademas reglas:
  windowrulev2 = float, class:^(manosegura-mano)$
  windowrulev2 = pin, class:^(manosegura-mano)$
  windowrulev2 = nofocus, class:^(manosegura-mano)$
Si no hay PyGObject/GTK, manosegura.py degrada a indicador en panel/status.
"""
import json, math, os, time
from pathlib import Path
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk, GLib
import cairo

ROOT = Path(__file__).resolve().parent.parent
MANO_F = ROOT / "state" / "mano.json"
PAUSED = ROOT / "state" / "paused.flag"
DISABLED = ROOT / "state" / "disabled.flag"
TAM = 72

class Mano(Gtk.Window):
    def __init__(self):
        super().__init__(title="ManoSegura mano")
        self.set_wmclass("manosegura-mano", "manosegura-mano")
        self.set_decorated(False); self.set_keep_above(True)
        self.set_accept_focus(False); self.set_focus_on_map(False)
        self.set_skip_taskbar_hint(True); self.set_skip_pager_hint(True)
        self.set_default_size(TAM, int(TAM*1.45))
        screen = self.get_screen(); visual = screen.get_rgba_visual()
        if visual: self.set_visual(visual)
        self.set_app_paintable(True)
        self.connect("draw", self.dibujar)
        self.gesto = "abierta"; self.ojos = True; self.pausa = False; self.ultimo = ""
        self.dest = None  # destino: viaja con la accion, nunca fijo en el centro
        GLib.timeout_add(30, self.tick)
    def tick(self):
        if DISABLED.exists():
            self.hide(); return True
        if PAUSED.exists():
            if not self.pausa:
                self.pausa = True; self.gesto = "espera"
                self.move(24, 48); self.show_all(); self.queue_draw()
            return True
        self.pausa = False
        try:
            raw = MANO_F.read_text(encoding="utf-8")
            if raw != self.ultimo:
                self.ultimo = raw; o = json.loads(raw)
                self.gesto = o.get("gesto", "abierta"); self.ojos = bool(o.get("ojos", True))
                if not o.get("visible") or self.gesto == "oculta":
                    self.hide(); return True
                # Desde arriba y viajando con la accion (vertical y horizontal):
                # destino por encima del punto, limitado a la pantalla.
                disp = Gdk.Display.get_default()
                mon = disp.get_monitor_at_point(int(o["x"]), int(o["y"])) if disp else None
                geo = mon.get_geometry() if mon else None
                dx = int(o["x"]) - TAM//2; dy = int(o["y"]) - int(TAM*1.45) - 10
                if geo:
                    dx = max(geo.x, min(dx, geo.x + geo.width - TAM))
                    dy = max(geo.y, min(dy, geo.y + geo.height - int(TAM*1.45)))
                self.dest = (dx, dy)
                if not self.get_visible():
                    self.move(dx, dy)
                self.show_all(); self.queue_draw()
                # Click-through: region de entrada vacia (nunca roba clics ni foco).
                self.input_shape_combine_region(cairo.Region(), 0, 0)
        except Exception:
            pass
        # Movimiento suave hacia el destino (interpolacion, sin saltos).
        if self.get_visible() and self.dest and not self.pausa:
            cx, cy = self.get_position()
            nx = cx + round((self.dest[0]-cx) * 0.35); ny = cy + round((self.dest[1]-cy) * 0.35)
            if abs(self.dest[0]-nx) <= 2: nx = self.dest[0]
            if abs(self.dest[1]-ny) <= 2: ny = self.dest[1]
            if (nx, ny) != (cx, cy): self.move(nx, ny)
        # Parpadeo breve cada ~4 s
        if self.get_visible() and int(time.time()) % 4 == 0 and (time.time() % 1) < 0.15:
            self.queue_draw()
        return True
    def dibujar(self, _w, cr):
        cr.set_operator(cairo.OPERATOR_CLEAR); cr.paint(); cr.set_operator(cairo.OPERATOR_OVER)
        u = TAM / 72.0
        cr.translate(0, TAM * 0.42)
        guante = (0.96, 0.97, 0.98); borde = (0.08, 0.47, 0.31); acento = (0.24, 0.86, 0.59)
        def dedo(x, y, w, h):
            cr.set_source_rgb(*guante); cr.save(); cr.translate((x+w/2)*u, (y+h/2)*u)
            cr.scale(w*u/2, h*u/2); cr.arc(0, 0, 1, 0, 2*math.pi); cr.restore(); cr.fill_preserve()
            cr.set_source_rgb(*borde); cr.set_line_width(3*u); cr.stroke()
        # Sombra suave bajo la mano (acabado profesional, no tapa el punto)
        cr.set_source_rgba(0.04, 0.07, 0.09, 0.28); cr.save(); cr.translate(37*u, 54*u)
        cr.scale(19*u, 14*u); cr.arc(0, 0, 1, 0, 2*math.pi); cr.restore(); cr.fill()
        dedo(16, 30, 40, 34)  # palma
        grad = cairo.LinearGradient(0, 58*u, 0, 68*u)  # puno con degradado
        grad.add_color_stop_rgb(0, *acento); grad.add_color_stop_rgb(1, 0.08, 0.55, 0.37)
        cr.set_source(grad); cr.rectangle(22*u, 58*u, 28*u, 10*u); cr.fill()
        dedos = {"abierta": [(8,18,12,26),(22,6,12,30),(36,6,12,30),(50,14,12,26),(54,34,14,12)],
                 "senalar": [(30,2,12,38),(44,26,12,16),(54,34,14,12)],
                 "pellizco": [(26,12,12,28),(44,20,12,24)],
                 "agarrar": [(18,24,12,18),(32,22,12,18),(46,24,12,18),(54,36,14,12)],
                 "rueda": [(22,6,12,30),(36,6,12,30)],
                 "teclado": [(14,22,11,24),(28,16,11,28),(42,22,11,24)],
                 "mirar": [(22,10,12,26),(38,10,12,26)],
                 "espera": [(8,18,12,26),(22,6,12,30),(36,6,12,30),(50,14,12,26)]}
        for d in dedos.get(self.gesto, dedos["abierta"]): dedo(*d)
        if self.gesto == "teclado":
            cr.set_source_rgb(*acento); cr.rectangle(8*u, 64*u, 56*u, 5*u); cr.fill()
        if self.ojos:
            cerrados = self.pausa or (int(time.time()) % 4 == 0 and (time.time() % 1) < 0.15)
            for ex in (18, 42):
                if cerrados:
                    cr.set_source_rgb(*borde); cr.set_line_width(3*u)
                    cr.arc((ex+7)*u, 3*u, 7*u, math.radians(15), math.radians(165)); cr.stroke()
                else:
                    cr.set_source_rgb(1, 1, 1); cr.save(); cr.translate((ex+7.5)*u, 2.5*u)
                    cr.scale(7.5*u, 8.5*u); cr.arc(0, 0, 1, 0, 2*math.pi); cr.restore(); cr.fill_preserve()
                    cr.set_source_rgb(*borde); cr.set_line_width(3*u); cr.stroke()
                    dx = 0 if self.gesto == "espera" else 1.5
                    dy = 0 if self.gesto == "espera" else (4.5 if self.gesto == "mirar" else 3.5)
                    cr.set_source_rgb(0.07, 0.35, 0.27); cr.save()  # iris
                    cr.translate((ex+7.5+dx)*u, (2.5+dy)*u); cr.scale(3.7*u, 4.3*u)
                    cr.arc(0, 0, 1, 0, 2*math.pi); cr.restore(); cr.fill()
                    cr.set_source_rgb(0, 0, 0); cr.save(); cr.translate((ex+7.5+dx)*u, (2.5+dy)*u)
                    cr.scale(2.3*u, 2.8*u); cr.arc(0, 0, 1, 0, 2*math.pi); cr.restore(); cr.fill()
                    cr.set_source_rgb(1, 1, 1); cr.arc((ex+8.5+dx)*u, (1.2+dy)*u, 0.9*u, 0, 2*math.pi); cr.fill()  # brillo
        return False

if __name__ == "__main__":
    Mano().show_all()
    Gtk.main()
