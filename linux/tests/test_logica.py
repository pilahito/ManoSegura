#!/usr/bin/env python3
"""Tests de la logica pura Linux (ejecutables en cualquier Linux, sin escritorio)."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import logica as L

fallos = total = 0
def comprobar(nombre, cond):
    global fallos, total
    total += 1
    print(("OK    " if cond else "FALLO ") + nombre)
    if not cond: fallos += 1

comprobar("ver < control < consola", L.nivel_valor("ver") < L.nivel_valor("control") < L.nivel_valor("consola"))
comprobar("gesto mover abierta", L.gesto_accion("move") == "abierta")
comprobar("gesto clic pellizco", L.gesto_accion("click") == "pellizco")
comprobar("gesto arrastrar agarrar", L.gesto_accion("drag") == "agarrar")
comprobar("gesto scroll rueda", L.gesto_accion("scroll") == "rueda")
comprobar("gesto escribir teclado", L.gesto_accion("type") == "teclado")
comprobar("gesto captura mirar", L.gesto_accion("screenshot") == "mirar")
comprobar("gesto consentimiento espera", L.gesto_accion("consentimiento") == "espera")
mons = [{"nombre": "DP-1", "id": "DEL 27", "primario": True,  "bounds": {"x":0,"y":0,"w":1920,"h":1080}},
        {"nombre": "HDMI-A-1", "id": "LG 24", "primario": False, "bounds": {"x":1920,"y":0,"w":1920,"h":1080}}]
comprobar("ventana entera en B", L.rect_en_monitor({"x":2000,"y":100,"w":800,"h":600}, mons[1]["bounds"]))
comprobar("ventana a medias rechazada", not L.rect_en_monitor({"x":1800,"y":100,"w":800,"h":600}, mons[1]["bounds"]))
comprobar("monitor del centro B", L.monitor_de_rect({"x":2000,"y":100,"w":800,"h":600}, mons) == 1)
comprobar("ventana a pantalla", L.ventana_a_pantalla(50, 60, {"x":2000,"y":100,"w":800,"h":600}) == {"x":2050,"y":160})
comprobar("pantalla a monitor", L.pantalla_a_monitor(2050, 160, mons[1]["bounds"]) == {"x":130,"y":160})
comprobar("elegir por numero", L.resolver_monitor("1", mons) == 1)
comprobar("elegir principal", L.resolver_monitor("principal", mons) == 0)
comprobar("elegir por nombre", L.resolver_monitor("HDMI", mons) == 1)
comprobar("elegir inexistente -1", L.resolver_monitor("9", mons) == -1)
comprobar("escala eco", L.escala_captura(1920, 960) == 0.5)
comprobar("coordenada eco", L.coordenada_imagen(100, 50, 0.5) == {"x":200,"y":100})
comprobar("ahorro 75", L.ahorro_pct(25, 100) == 75)
comprobar("paso monitor valido", L.paso_valido({"cmd":"monitor","args":["1"]}) is None)
comprobar("paso monitor sin destino", L.paso_valido({"cmd":"monitor","args":[]}) is not None)
comprobar("lote nivel consola", L.lote_valido([{"cmd":"tree","args":[]},{"cmd":"console","args":["git status"]}])["nivel_max"] == "consola")
comprobar("git permitido", L.comando_consola("git status") is None)
comprobar("ls permitido en Linux", L.comando_consola("ls -la") is None)
comprobar("rm -rf bloqueado", L.comando_consola("rm -rf /") is not None)
comprobar("sudo bloqueado", L.comando_consola("sudo ls") is not None)
comprobar("shutdown bloqueado", L.comando_consola("shutdown now") is not None)
comprobar("encadenado malo rechazado", L.comando_consola("git status; rm -rf x") is not None)
rc = L.respuesta_compacta({"ok": True, "cmd": "monitor", "monitor": 1, "mano": True, "ruido": "fuera"})
comprobar("respuesta compacta", '"monitor":1' in rc and "ruido" not in rc)


comprobar("estado activa verde", L.estado_visual("activa")["color"] == "verde")
comprobar("estado pausa ambar", L.estado_visual("pausa")["color"] == "ambar")
comprobar("estado desactivada rojo", L.estado_visual("desactivada")["color"] == "rojo")
comprobar("estado desconocido gris", L.estado_visual("loquesea")["color"] == "gris")
comprobar("icono consola", L.icono_accion("console") == "▸_")
comprobar("icono captura ojos", L.icono_accion("screenshot") == "👀")
comprobar("paleta acento", L.PALETA["acento"] == "#3DDC97")

# 2.4: control total + administrador
comprobar("modo sin fecha apagado", not L.modo_activo(None, 100))
comprobar("modo vigente", L.modo_activo(200, 100))
comprobar("modo caducado", not L.modo_activo(50, 100))
comprobar("open exige total", L.ambito_permite("open", False) is not None)
comprobar("open con total", L.ambito_permite("open", True) is None)
comprobar("click sin total vale", L.ambito_permite("click", False) is None)
comprobar("sudo sin admin bloqueado", L.clasificar_consola("sudo ls")["clase"] == "bloqueado")
comprobar("sudo con admin permitido", L.clasificar_consola("sudo ls", admin_activo=True)["clase"] == "permitido")
comprobar("sudo marca privilegio", L.clasificar_consola("sudo ls", admin_activo=True)["sudo"])
comprobar("admin amplia lista", L.clasificar_consola("systemctl status", admin_activo=True)["clase"] == "permitido")
comprobar("systemctl sin admin/total bloqueado", L.clasificar_consola("systemctl status")["clase"] == "bloqueado")
comprobar("rm destructivo confirmar", L.clasificar_consola("rm fichero.txt")["clase"] == "confirmar")
comprobar("rm -rf / catastrofico siempre", L.clasificar_consola("sudo rm -rf /", admin_activo=True)["clase"] == "bloqueado")
comprobar("mkfs catastrofico con admin", L.clasificar_consola("sudo mkfs /dev/sda", admin_activo=True)["clase"] == "bloqueado")
comprobar("shutdown confirmar no auto", L.clasificar_consola("shutdown now")["clase"] == "confirmar")
comprobar("encadenado con destructivo confirmar", L.clasificar_consola("git status; rm x")["clase"] == "confirmar")
comprobar("paso open valido", L.paso_valido({"cmd":"open","args":["firefox"]}) is None)
comprobar("open nivel control", L.nivel_comando("open") == "control")
rc24 = L.respuesta_compacta({"ok": True, "cmd": "status", "ambito": "total", "admin": True})
comprobar("respuesta compacta ambito/admin", '"ambito":"total"' in rc24 and '"admin":true' in rc24)

print(f"\n{total-fallos}/{total} tests OK")
sys.exit(1 if fallos else 0)
