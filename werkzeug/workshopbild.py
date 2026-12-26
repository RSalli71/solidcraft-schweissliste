"""Erzeugt docs/workshop-cover.png (1600 x 1200) für „Upload Cover“ im Workshop.

Aufruf:  python werkzeug/workshopbild.py
Öffnet kurz ein EIGENES Fenster (siehe fensterprobe.py) mit dem erfundenen Tischgestell, nimmt das 3D-Bild auf und setzt
Titel, Positionsnummern und die Tabellenzeilen aus einem Lauf des Plugins dazu. Links oben bleibt frei: Dort liegt auf der
Karte das Schild „Plugin“. Braucht Pillow und numpy, dazu Arial. Keine echte Zeichnung verwenden: Das Bild wird veröffentlicht.
"""
import os
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dialogbild import DOCS, Steuerung
from fensterprobe import PAKET, Fenster
from titelbild import tischgestell

S = 2  # doppelt zeichnen, dann verkleinern
BREITE, HOEHE = 1600, 1200
ORANGE, HELL, MATT, DUNKEL = (255, 159, 28), (244, 247, 251), (160, 176, 198), (24, 30, 44)
# Je Positionsnummer: Punkt auf dem Rohr und Mitte des Kreises, in Pixeln der Aufnahme (2400 x 1800).
NUMMERN = {"5": ((1009, 432), (868, 284)), "3": ((1606, 490), (1725, 325)), "4": ((840, 857), (982, 797)),
           "1": ((1096, 1217), (976, 1443)), "2": ((1779, 1315), (1801, 1562))}


def aufnahme():
    """Gibt das 3D-Bild des Gestells und die Zeilen der englischen Tabelle zurück."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
        modell = Path(t) / "table-frame.sc"
        tischgestell(modell)
        f = Fenster(modell, t)
        try:
            c = f.befehl("plugin.check", path=PAKET.as_posix())
            r = f.befehl("plugin.run", path=PAKET.as_posix(), approval=c["approval"], entry="stueckliste", params={"sprache": "en"})
            f.befehl("browser.visibility", visible=False, folder="sketches")
            s = Steuerung(f)
            s.ruf("ui.set", dark=True)
            s.ruf("ui.resize", width=BREITE, height=HOEHE)
            time.sleep(1)
            s.ruf("ui.camera", fit=True)
            time.sleep(1.5)
            bild = Path(os.path.realpath(t)) / "gestell.png"
            s.ruf("ui.render", path=bild.as_posix(), width=2400, height=1800, grid=False, axes=False)
            return np.asarray(Image.open(bild).convert("RGB")).astype(float), r["result"]["zeilen"]
        finally:
            f.zu()
            time.sleep(1)


def schrift(groesse, fett=True):
    return ImageFont.truetype(f"C:/Windows/Fonts/{'arialbd' if fett else 'arial'}.ttf", round(groesse * S))


def zusammensetzen(roh, zeilen):
    if [z[0] for z in zeilen] != sorted(NUMMERN):
        raise SystemExit(f"Positionen passen nicht zu NUMMERN: {zeilen}")
    y, x = np.linspace(0, 1, HOEHE * S)[:, None, None], np.linspace(0, 1, BREITE * S)[None, :, None]
    grund = np.array([22, 30, 46.0]) * (1 - y) + np.array([10, 14, 24.0]) * y + 14 * np.exp(-((x - 0.3) ** 2 + (y - 0.55) ** 2) / 0.12)
    bild = Image.fromarray(grund.clip(0, 255).astype("uint8"))

    # Gestell vom einfarbigen Hintergrund freistellen, Stahl aufhellen
    alpha = (np.abs(roh - roh[5, 5]).max(axis=2) / 14).clip(0, 1)
    ys, xs = np.where(alpha > 0.5)
    x0, x1, y0, y1 = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    farbe = (roh * [1.42, 1.48, 1.56]).clip(0, 255)
    g = Image.fromarray(np.dstack([farbe, alpha * 255]).astype("uint8"), "RGBA").crop((x0, y0, x1, y1))
    mass, gx, gy = 850 * S / g.height, 75 * S, 300 * S
    g = g.resize((round(g.width * mass), 850 * S), Image.LANCZOS)
    bild.paste(g, (gx, gy), g)
    d = ImageDraw.Draw(bild)

    def kreis(cx, cy, text, r):
        d.ellipse((cx - r * S, cy - r * S, cx + r * S, cy + r * S), fill=ORANGE)
        d.text((cx, cy), text, font=schrift(62 * r / 45), fill=(18, 22, 32), anchor="mm")

    for nummer, punkte in NUMMERN.items():
        (zx, zy), (mx, my) = ((gx + (px - x0) * mass, gy + (py - y0) * mass) for px, py in punkte)
        d.line((mx, my, zx, zy), fill=ORANGE, width=7 * S)
        d.ellipse((zx - 11 * S, zy - 11 * S, zx + 11 * S, zy + 11 * S), fill=ORANGE)
        kreis(mx, my, nummer, 45)

    d.text((1555 * S, 62 * S), "Weldment Cut List", font=schrift(112), fill=HELL, anchor="rt")
    d.text((1555 * S, 192 * S), "Stückliste Schweißteil", font=schrift(60, False), fill=MATT, anchor="rt")

    tx, ty, tb, kopf, zh = 885, 400, 670, 84, 112
    d.rounded_rectangle([v * S for v in (tx, ty, tx + tb, ty + kopf + zh * len(zeilen))], 20 * S, fill=(247, 249, 252))
    d.rounded_rectangle([v * S for v in (tx, ty, tx + tb, ty + kopf)], 20 * S, fill=(43, 92, 230), corners=(True, True, False, False))
    spalten = ((tx + 65, "mm"), (tx + 168, "mm"), (tx + 408, "rm"), (tx + tb - 22, "rm"))
    for (cx, anker), text in zip(spalten, ("Item", "Qty", "Cut length", "Cut angles")):
        d.text((cx * S, (ty + kopf / 2) * S), text, font=schrift(36), fill="white", anchor=anker)
    for i, z in enumerate(zeilen):
        cy = ty + kopf + zh * (i + 0.5)
        if i:
            d.line([v * S for v in (tx, cy - zh / 2, tx + tb, cy - zh / 2)], fill=(203, 211, 224), width=3 * S)
        kreis((tx + 65) * S, cy * S, z[0], 39)
        for (cx, anker), text, gr in zip(spalten[1:], (z[1], z[3], z[4]), (54, 54, 36)):
            d.text((cx * S, cy * S), text, font=schrift(gr), fill=DUNKEL, anchor=anker)
    return bild.resize((BREITE, HOEHE), Image.LANCZOS)


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ziel = DOCS / "workshop-cover.png"
    zusammensetzen(*aufnahme()).save(ziel, optimize=True)  # neues Bild, also ohne Metadaten
    print(ziel.name, Image.open(ziel).size, ziel.stat().st_size, "Bytes")
    print("### fertig")


if __name__ == "__main__":
    main()
