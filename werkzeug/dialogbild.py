"""Erzeugt docs/dialog.png (englisch) und docs/dialog.de.png: der Dialog am erfundenen Tischgestell.

Aufruf:  python werkzeug/dialogbild.py
Öffnet je Sprache kurz ein EIGENES Fenster mit eigenen Einstellungen (siehe fensterprobe.py) und schickt ihm über das
Steuerprotokoll `ui.*`. Das Fenster darf dabei nicht verdeckt sein. Keine echte Zeichnung verwenden: Die Bilder werden
veröffentlicht. Braucht Pillow.
"""
import json
import math
import os
import socket
import sys
import tempfile
import time
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fensterprobe import PAKET, Fenster
from titelbild import tischgestell

ZIP = Path(__file__).resolve().parent.parent / "paket" / "schweissliste.zip"
DOCS = ZIP.parent.parent / "docs"
BREITE, HOEHE, TITELLEISTE = 1600, 840, 38


class Steuerung:
    def __init__(self, fenster):
        self.s = socket.create_connection(("127.0.0.1", fenster.port), 10)
        self.s.settimeout(40)
        self.f, self.n, self.token = self.s.makefile("r", encoding="utf-8"), 0, fenster.token

    def ruf(self, methode, **params):
        self.n += 1
        self.s.sendall((json.dumps({"id": self.n, "method": methode, "params": params, "token": self.token}) + "\n").encode())
        while True:
            a = json.loads(self.f.readline())
            if a.get("id") == self.n:
                if not a["ok"]:
                    raise RuntimeError(f"{methode}: {str(a)[:500]}")
                return a["result"]


def aufnahme(modell, sprache, ziel):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
        f = Fenster(modell, t, erlaubt=[ZIP.parent])
        try:
            d = f.befehl("plugin.install", path=ZIP.as_posix(), dry_run=True)
            f.befehl("plugin.install", path=ZIP.as_posix(), approval=d["approval"], archive=d["archive"], approve={"command_groups": [], "folders": []})
            # Ein Lauf vorher: Der Dialog öffnet dann mit gemerkter Sprache und Zeichnung, wie beim zweiten Klick.
            c = f.befehl("plugin.check", path=PAKET.as_posix())
            f.befehl("plugin.run", path=PAKET.as_posix(), approval=c["approval"], entry="stueckliste", params={"sprache": sprache})
            f.befehl("browser.visibility", visible=False, folder="sketches")
            s = Steuerung(f)
            s.ruf("ui.prefs", language=sprache)
            s.ruf("ui.resize", width=BREITE, height=HOEHE)
            s.ruf("ui.set", tab="WELDMENTS")
            time.sleep(1)
            c = s.ruf("ui.camera", fit=True)
            # Modell nach links aus dem Dialog rücken: Ziel entlang der Bildwaagrechten verschieben.
            weg = 0.12 * c["distance"]
            s.ruf("ui.camera", target=[c["target"][0] + weg * math.cos(c["yaw"]), c["target"][1] - weg * math.sin(c["yaw"]), c["target"][2]],
                  distance=c["distance"] * 1.1)
            # Den Knopf wirklich drücken: Nur so heißt der Knopf im Dialog wie beim Benutzer.
            griff = s.ruf("ui.handles", prefix="button:")
            knopf = [g for g in griff if "schweissliste" in g["name"]]
            if len(knopf) != 1:
                raise RuntimeError(f"Knopf nicht gefunden: {[g['name'] for g in griff]}")
            s.ruf("ui.click", x=knopf[0]["x"], y=knopf[0]["y"])
            s.ruf("ui.move", x=BREITE / 3, y=HOEHE - 120)
            time.sleep(3)  # Dialog-Hook und Kamerafahrt
            bild = Path(os.path.realpath(t)) / "fenster.png"
            s.ruf("ui.screenshot", path=bild.as_posix())
            b = Image.open(bild).convert("RGB")
            rand = round(TITELLEISTE * b.width / BREITE)
            b.crop((0, rand, b.width, b.height)).save(ziel, optimize=True)  # neues Bild, also ohne Metadaten
        finally:
            f.zu()
            time.sleep(1)
    print(ziel.name, Image.open(ziel).size, ziel.stat().st_size, "Bytes")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    with tempfile.TemporaryDirectory() as t:
        modell = Path(t) / "table-frame.sc"
        tischgestell(modell)
        aufnahme(modell, "en", DOCS / "dialog.png")
        aufnahme(modell, "de", DOCS / "dialog.de.png")
    print("### fertig")


if __name__ == "__main__":
    main()
