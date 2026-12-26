"""Erzeugt docs/cover.png für den Workshop: ein erfundenes Tischgestell mit englischer Tabelle (ohne Fenster).

Aufruf:  python werkzeug/titelbild.py
Braucht Pillow. Keine echte Zeichnung verwenden: Das Bild wird veröffentlicht.
"""
import sys
import tempfile
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lauf
from probe import k

GROSS = {"kind": "rect_tube", "width": 40, "height": 40, "wall": 2, "outer_radius": 4, "inner_radius": 2}
KLEIN = {"kind": "rect_tube", "width": 30, "height": 30, "wall": 2, "outer_radius": 4, "inner_radius": 2}
L, B, H = 1000, 600, 800


def rohre(nr, name, profil, ebene, linien, zu=False):
    """Je Linienzug eine Skizze und ein Rahmenprofil."""
    s = []
    for i, punkte in enumerate(linien):
        n = f"S{nr}_{i}"
        s += [k("sketch.create", plane=ebene, name=n), k("sketch.line", points=punkte, closed=zu), k("sketch.finish"),
              k("frame.member", sketch=n, lines=[f"l{j + 1}" for j in range(len(punkte) if zu else 1)], profile=profil, corner="mitre", body_name=name)]
    return s


def tischgestell(modell):
    """Speichert das Gestell mit Werkstoff und einer Zeichnung, noch ohne Tabelle."""
    xy = lambda z: {"origin": [0, 0, z], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]}
    xz = lambda y: {"origin": [0, y, 0], "x_dir": [1, 0, 0], "y_dir": [0, 0, 1]}
    s = rohre(1, "SHS 40x40x2", GROSS, xy(H), [[[0, 0], [L, 0], [L, B], [0, B]]], True)
    for i, y in enumerate((0, B)):
        s += rohre(2 + i, "SHS 40x40x2", GROSS, xz(y), [[[x, 0], [x, H - 20]] for x in (0, L)])
    s += rohre(4, "SHS 30x30x2", KLEIN, xy(200), [[[20, y], [L - 20, y]] for y in (0, B)] + [[[x, 20], [x, B - 20]] for x in (0, L)])
    d, f = lauf.cli([*s, k("inspect.measure")], extra=["--save", str(modell)])
    if d is None:
        raise SystemExit(f"Modell: {f[:900]}")
    koerper = [b["name"] for b in d[-1]["bodies"]]
    d, f = lauf.cli([k("material.assign", bodies=koerper, material="Steel"),
                     k("drawing.create", name="Table frame", standard_views=True)], modell, ["--save", str(modell)])
    if d is None:
        raise SystemExit(f"Zeichnung: {f[:900]}")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    with tempfile.TemporaryDirectory() as t:
        modell = Path(t) / "table-frame.sc"
        tischgestell(modell)
        d, f = lauf.cli([lauf.schritt({"sprache": "en", "platz_en": "oben_links"})], modell, ["--save", str(modell)])
        if d is None:
            raise SystemExit(f"Tabelle: {f[:900]}")
        print(d[-1]["result"]["meldung"])
        for z in d[-1]["result"]["zeilen"]:
            print("  ", " | ".join(z))
        d, f = lauf.cli([k("drawing.list")], modell)
        zid = d[0]["drawings"][0]["id"]
        d, f = lauf.cli([k("drawing.open", drawing=zid)], modell)
        bild = Path(t) / "blatt.png"
        _, f = lauf.cli([k("drawing.open", drawing=zid), k("drawing.export", sheet=d[0]["sheets"][0]["id"], format="png", dpi=200, path=bild.as_posix())], modell)
        if not bild.exists():
            raise SystemExit(f"Bild: {f[:900]}")
        b = Image.open(bild).convert("RGB")
        # Der Workshop zeigt 4:3 und klein: nur die Ecke mit Tabelle, Draufsicht und Raumbild.
        x, y, w = round(0.012 * b.width), round(0.017 * b.height), round(0.572 * b.width)
        ganz = b.crop((x, y, x + w, y + round(w * 3 / 4)))
    ziel = lauf.WURZEL / "docs" / "cover.png"
    ziel.parent.mkdir(exist_ok=True)
    ganz.save(ziel, optimize=True)  # neues Bild, also ohne Metadaten
    print(ziel.name, ganz.size, ziel.stat().st_size, "Bytes")
    print("### fertig")


if __name__ == "__main__":
    main()
