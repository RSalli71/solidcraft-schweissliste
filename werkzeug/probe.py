"""Misst das gebaute Paket an Prüfrahmen, deren Maße von Hand feststehen (ohne Installation, ohne Fenster).

Aufruf:  python werkzeug/probe.py [<fall> …]
Die Fälle laufen zu dritt gleichzeitig. Schluss: „N von M in Ordnung“, Exit 0 nur, wenn alles stimmt.
"""
import math
import re
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lauf

QUADRAT = {"kind": "rect_tube", "width": 40, "height": 40, "wall": 2, "outer_radius": 4, "inner_radius": 2}
RUND = {"kind": "round_tube", "diameter": 42.4, "wall": 2.6}
WINKEL = {"kind": "angle", "height": 50, "width": 50, "thickness": 5, "root_radius": 7, "toe_radius": 3.5}
FLACH = {"kind": "bar", "width": 40, "height": 5}


# Für den Vergleich mit dem Hüllmaß: jede Profilart, auch mit Rundungen am Schenkelende.
ALLE = {
    "QR40": QUADRAT, "RR42": RUND, "FL40x5": FLACH, "L50": WINKEL,
    "RHS60x40": {"kind": "rect_tube", "width": 60, "height": 40, "wall": 3, "outer_radius": 6, "inner_radius": 3},
    "RD30": {"kind": "round_bar", "diameter": 30},
    "L100x50x8": {"kind": "angle", "height": 100, "width": 50, "thickness": 8, "root_radius": 8, "toe_radius": 5},
    "HEB100": {"kind": "i_beam", "height": 100, "width": 100, "web": 6, "flange": 10, "root_radius": 12},
    "UNP100": {"kind": "channel", "height": 100, "width": 50, "web": 6, "flange": 8.26, "flange_slope": math.degrees(math.atan(0.08)),
               "root_radius": 8.5, "toe_radius": 4.5},
    "IPE80": {"kind": "i_beam", "height": 80, "width": 46, "web": 3.8, "flange": 5.2, "root_radius": 5},
}
HEB = ALLE["HEB100"]
# UNP 220: Umriss- und Flächenschwerpunkt fallen fast zusammen, die Symmetrie darf nicht geraten werden.
UNP220 = {"kind": "channel", "height": 220, "width": 80, "web": 9, "flange": 12.14, "flange_slope": math.degrees(math.atan(0.08)),
          "root_radius": 12.5, "toe_radius": 6.5}


def k(command, **params):
    return {"command": command, "params": params}


def rahmen(profil, name, punkte, zu=False, ecke="mitre", skizze="S1"):
    n = len(punkte) if zu else len(punkte) - 1
    return [k("sketch.create", plane="XY", name=skizze), k("sketch.line", points=punkte, closed=zu), k("sketch.finish"),
            k("frame.member", sketch=skizze, lines=[f"l{i + 1}" for i in range(n)], profile=profil, corner=ecke, body_name=name)]


def schnitt(ebene, punkte, name):
    """Schneidet ein Dreieck durch alles, beidseits der Ebene."""
    return [k("sketch.create", plane=ebene, name=name), k("sketch.line", points=punkte, closed=True), k("sketch.finish"),
            k("solid.extrude", distance=400, direction="symmetric", operation="cut", name="Schnitt " + name)]


def schraeg(grad, name, ziel, rechts, y=0):
    """45°-Schnitt am Stabende; die Schnittebene ist um `grad` um die Stabachse (+X) gedreht."""
    c, s = math.cos(math.radians(grad)), math.sin(math.radians(grad))
    ecken = [[480, -120], [720, 120], [1000, 120], [1000, -120]] if rechts else [[-20, -120], [220, 120], [-20, 120]]
    return [k("sketch.create", plane={"origin": [0, y, 0], "x_dir": [1, 0, 0], "y_dir": [0, c, s]}, name=name),
            k("sketch.line", points=ecken, closed=True), k("sketch.finish"),
            k("solid.extrude", distance=400, direction="symmetric", operation="cut", targets=[ziel], name="Schnitt " + name)]


def zwei(profil, name, g1, g2, ende=700):
    """Zwei Stäbe mit je einem 45°-Schnitt, dessen Mitte bei x = 600 liegt, um g1 bzw. g2 gedreht; links ab x = 100."""
    s = rahmen(profil, name, [[100, 0], [ende, 0]], ecke="none") + rahmen(profil, name, [[100, 400], [ende, 400]], ecke="none", skizze="S2")
    return s + schraeg(g1, "A", name, True) + schraeg(g2, "B", name + " (2)", True, 400)


ZEICHNUNG = [k("drawing.create", name="Z")]
RECHTECK = [[0, 0], [800, 0], [800, 500], [0, 500]]
STAB = [[0, 0], [500, 0]]
# Gehrung am rechten Ende in der Zeichenebene, Spitze unten; am linken Ende hochkant (XZ).
RECHTS_XY_ZU = [[501, -21], [501, 21], [459, 21]]  # Schnittlinie durch (500, −20) und (460, 20)
LINKS_XY_GEGEN = [[-1, -21], [-1, 21], [41, 21]]
LINKS_XZ = [[-1, -21], [-1, 21], [41, 21]]
# Rundrohr Ø 42,4: 45°-Schnitte, deren Spitze genau bei x = 0 bzw. 500 liegt. Die Naht des Zylinders
# kann nur an einer Stelle des Umfangs liegen, also prüfen mindestens drei der vier Richtungen den Radius.
R = 21.2
RUND_RECHTS = {v: [[501, v * (-R - 1)], [501, v * (R + 1)], [500 - 2 * R - 1, v * (R + 1)]] for v in (1, -1)}
RUND_LINKS = {v: [[-1, v * (-R - 1)], [-1, v * (R + 1)], [2 * R + 1, v * (R + 1)]] for v in (1, -1)}


def zeile(stk, profil, laenge, winkel, lage, stoff="", kg=""):
    return [str(stk), profil, laenge, winkel, lage, stoff, kg]


Q_FLAECHE = 40 * 40 - 36 * 36 - (4 - math.pi) * (4 ** 2 - 2 ** 2)
FAELLE = {
    # Gehrungsrahmen: außen = Achsmaß + Rohrbreite.
    "quadrat_gehrung": (rahmen(QUADRAT, "QR", RECHTECK, True), [
        zeile(2, "QR", "840,0", "45,0° / 45,0°", "gegengleich"), zeile(2, "QR", "540,0", "45,0° / 45,0°", "gegengleich")]),
    "rundrohr_gehrung": (rahmen(RUND, "RR", RECHTECK, True), [
        zeile(2, "RR", "842,4", "45,0° / 45,0°", "gegengleich"), zeile(2, "RR", "542,4", "45,0° / 45,0°", "gegengleich")]),
    "z_form_parallel": (rahmen(QUADRAT, "QR", [[0, 0], [300, 0], [300, 400], [700, 400]]), [
        zeile(1, "QR", "440,0", "45,0° / 45,0°", "parallel"), zeile(1, "QR", "420,0", "0° / 45,0°", ""),
        zeile(1, "QR", "320,0", "0° / 45,0°", "")]),
    "verdreht": (rahmen(QUADRAT, "QR", STAB, ecke="none") + schnitt("XY", RECHTS_XY_ZU, "A") + schnitt("XZ", LINKS_XZ, "B"), [
        zeile(1, "QR", "500,0", "45,0° / 45,0°", "verdreht ±90°")]),
    "gegengleich_geschnitten": (rahmen(QUADRAT, "QR", STAB, ecke="none") + schnitt("XY", RECHTS_XY_ZU, "A") + schnitt("XY", LINKS_XY_GEGEN, "B"), [
        zeile(1, "QR", "500,0", "45,0° / 45,0°", "gegengleich")]),
    "rundrohr_spitze_1": (rahmen(RUND, "RR", STAB, ecke="none") + schnitt("XY", RUND_RECHTS[1], "A") + schnitt("XZ", RUND_LINKS[1], "B"), [
        zeile(1, "RR", "500,0", "45,0° / 45,0°", "verdreht ±90°")]),
    "rundrohr_spitze_2": (rahmen(RUND, "RR", STAB, ecke="none") + schnitt("XZ", RUND_RECHTS[-1], "A") + schnitt("XY", RUND_LINKS[-1], "B"), [
        zeile(1, "RR", "500,0", "45,0° / 45,0°", "verdreht ±90°")]),
    "komponenten": (rahmen(QUADRAT, "QR", RECHTECK, True) + [k("component.from_bodies", bodies=["QR", "QR (2)", "QR (3)", "QR (4)"])], [
        zeile(2, "QR", "840,0", "45,0° / 45,0°", "gegengleich"), zeile(2, "QR", "540,0", "45,0° / 45,0°", "gegengleich")]),
    "stahl": (rahmen(QUADRAT, "QR", STAB, ecke="none") + [k("material.assign", bodies=["QR"], material="Steel")], [
        zeile(1, "QR", "500,0", "0° / 0°", "", "Steel", f"{Q_FLAECHE * 500 * 7.85e-6:.2f}".replace(".", ","))]),
    "bohrung": (rahmen(QUADRAT, "QR", STAB, ecke="none") + [k("solid.hole", position=[250, 0, 20], diameter=9)], [
        zeile(1, "QR", "500,0", "0° / 0°", "mit Bohrung/Bearbeitung")]),
    "ausgeklinkt": (rahmen(QUADRAT, "QR", STAB, ecke="none")
                    + [k("solid.box", length=30, width=50, height=20, corner=[480, -25, 5], operation="cut")], [
        zeile(1, "QR", "500,0", "", "ausgeklinkt – Länge und Schnitt prüfen")]),
    "blech_und_umbenannt": (rahmen(QUADRAT, "QR", STAB, ecke="none") + [
        k("body.rename", body="QR", name="Mein Holm"),
        k("solid.box", length=100, width=100, height=8, corner=[600, 0, 0], operation="new", body_name="Fußplatte"),
        k("solid.box", length=100, width=100, height=8, corner=[800, 0, 0], operation="new", body_name="Fußplatte (2)")], [
        zeile(1, "QR", "500,0", "0° / 0°", ""), zeile(2, "Fußplatte", "", "", "kein Rahmenprofil – Modell prüfen")]),
    # Achse durch die Mitte des umschließenden Quadrats: außen = Achsmaß + 50.
    "winkelstahl": (rahmen(WINKEL, "L50", RECHTECK, True), [
        zeile(2, "L50", "850,0", "45,0° / 45,0°", "gegengleich, Spitze an der Ferse"),
        zeile(2, "L50", "550,0", "45,0° / 45,0°", "gegengleich, Spitze an der Ferse")]),
    "heb_flansch_und_steg": (zwei(HEB, "HEB", 0, 90), [
        zeile(1, "HEB", "550,0", "0° / 45,0°", "Schnittseite im Modell prüfen, andere Ausführung – Modell prüfen")] * 2),
    "rechteck_flach_und_hochkant": (zwei(ALLE["RHS60x40"], "RHS", 0, 90), "seiten"),
    "rundrohr_verdreht_gleich": (zwei(RUND, "RR", 0, 37), [zeile(2, "RR", "521,2", "0° / 45,0°", "")]),
    "parameter_flachstahl": ([k("parameters.add", name="b", expression="40 mm")]
                             + rahmen({"kind": "bar", "width": "b", "height": 5, "corner_radius": 1}, "FL", [[0, 0], [30, 0]], ecke="none"), [
        zeile(1, "FL", "30,0", "0° / 0°", "")]),
    "werkzeugrohr": (rahmen(QUADRAT, "QR40", STAB, ecke="none")
                     + rahmen({"kind": "rect_tube", "width": 30, "height": 30, "wall": 2}, "QR30", [[480, -100], [480, 100]], ecke="none", skizze="S2")
                     + [k("solid.combine", target="QR40", tools=["QR30"], operation="cut", keep_tools=True)], [
        # Das hohle Werkzeug lässt in jeder Seitenwand ein 26 × 26 großes Reststück stehen (eigene Körper).
        # Die Länge bleibt leer: gebogene Kanten an den Eckrundungen sind nach dem Ausschnitt nicht alle bestimmbar.
        zeile(1, "QR30", "200,0", "0° / 0°", ""), zeile(2, "QR40", "26,0", "0° / 0°", "mit Bohrung/Bearbeitung, Querschnitt prüfen, auf Spiegelteile prüfen"),
        zeile(1, "QR40", "", "", "ausgeklinkt – Länge und Schnitt prüfen")]),
    "platte_um_rohr": (rahmen(QUADRAT, "QR40", STAB, ecke="none")
                       + [k("solid.box", length=8, width=100, height=100, corner=[200, -50, -50], operation="new", body_name="Platte"),
                          k("solid.combine", target="Platte", tools=["QR40"], operation="cut", keep_tools=True)], [
        # Platte mit Ausschnitt und das Reststück im Rohr: zwei Körper, beide kein Profil.
        zeile(1, "QR40", "500,0", "0° / 0°", "")] + [zeile(1, "Platte", "", "", "kein Rahmenprofil – Modell prüfen")] * 2),
    "laengsschlitz": (rahmen(QUADRAT, "QR", STAB, ecke="none")
                      + [k("solid.box", length=600, width=10, height=10, corner=[-50, -5, 12], operation="cut")], [
        zeile(1, "QR", "500,0", "0° / 0°", "Querschnitt prüfen")]),
    "heb_halbiert_kurz": (rahmen(HEB, "HEB", STAB, ecke="none")
                          + rahmen(HEB, "HEBK", [[0, 300], [20, 300]], ecke="none", skizze="S2")
                          + [k("solid.box", length=600, width=200, height=100, corner=[-50, -100, 0], operation="cut", targets=["HEB"])], [
        zeile(1, "HEB", "500,0", "0° / 0°", "Querschnitt prüfen"), zeile(1, "HEBK", "20,0", "0° / 0°", "")]),
    "bohrungen_verschieden": (rahmen(QUADRAT, "QR", STAB, ecke="none")
                              + rahmen(QUADRAT, "QR", [[0, 200], [500, 200]], ecke="none", skizze="S2")
                              + [k("solid.hole", position=[100, 0, 20], diameter=9), k("solid.hole", position=[250, 200, 20], diameter=9)], [
        zeile(1, "QR", "500,0", "0° / 0°", "mit Bohrung/Bearbeitung, andere Ausführung – Modell prüfen")] * 2),
    "unp220_a": (zwei(UNP220, "UNP", 0, 180, 900), "unp"),
    "unp220_b": (zwei(UNP220, "UNP", 90, -90, 900), "unp"),
    "winkel_scharf_links_rechts": (
        rahmen(dict(ALLE["L100x50x8"], root_radius=0, toe_radius=0), "L", [[100, 0], [700, 0]], ecke="none")
        + rahmen(dict(ALLE["L100x50x8"], root_radius=0, toe_radius=0), "L", [[0, 400], [600, 400]], ecke="none", skizze="S2")
        + schraeg(45, "A", "L", True) + schraeg(45, "B", "L (2)", False, 400), "getrennt"),
    "normgroesse": (rahmen({"size": "SHS 100x100x5"}, "SHS", STAB, ecke="none")
                    + rahmen({"size": "RSA 50x50x5"}, "RSA", [[0, 300], [500, 300]], ecke="none", skizze="S2"), [
        zeile(1, "RSA", "500,0", "0° / 0°", ""), zeile(1, "SHS", "500,0", "0° / 0°", "")]),
    "loch_oben_unten": (zwei(QUADRAT, "QR", 0, 0) + [
        k("solid.cylinder", diameter=9, height=10, base=[200, 0, 14], axis="Z", operation="cut", targets=["QR"]),
        k("solid.cylinder", diameter=9, height=10, base=[200, 400, -24], axis="Z", operation="cut", targets=["QR (2)"])], [
        zeile(2, "QR", "520,0", "0° / 45,0°", "mit Bohrung/Bearbeitung, auf Spiegelteile prüfen")]),
    # Sattel plus Kerbe, deren Ebene durch die Punkte der Sattelkante geht: Ohne Bogenlängen-Probe stünde 412,5 da.
    "sattel_kerbe": (rahmen(RUND, "RR", [[-250, 0], [250, 0]], ecke="none")
                     + [k("sketch.create", plane="YZ", name="S2"), k("sketch.line", points=[[0, 0], [0, 400]]), k("sketch.finish"),
                        k("frame.member", sketch="S2", lines=["l1"], profile=dict(RUND, diameter=33.7), corner="none", body_name="R2"),
                        k("frame.trim", members=["R2"], to=[{"body": "RR"}]),
                        k("sketch.create", plane="YZ", name="Ker"),
                        k("sketch.line", points=[[9, 39.2], [30, 81.2], [30, 120], [9, 120]], closed=True), k("sketch.finish"),
                        k("solid.extrude", distance=100, direction="symmetric", operation="cut", targets=["R2"], name="Ker")], [
        zeile(1, "R2", "", "", "ausgeklinkt – Länge und Schnitt prüfen"), zeile(1, "RR", "500,0", "0° / 0°", "")]),
    "viele_teile": ([s for i in range(109) for s in rahmen({"kind": "bar", "width": 20, "height": 10}, "FL", [[0, 50 * i], [300, 50 * i]], ecke="none", skizze=f"S{i}")], [
        zeile(109, "FL", "300,0", "0° / 0°", "")]),
    "sattelschnitt": (rahmen({"kind": "round_tube", "diameter": 60.3, "wall": 3}, "RR60", [[0, -150], [0, 150]], ecke="none")
                      + rahmen(RUND, "RR42", STAB, ecke="none", skizze="S2")
                      + [k("solid.cylinder", diameter=60.3, height=400, base=[0, -200, 0], axis="Y", operation="cut", targets=["RR42"])], [
        zeile(1, "RR42", "", "", "ausgeklinkt – Länge und Schnitt prüfen"), zeile(1, "RR60", "300,0", "0° / 0°", "")]),
    "flach_kurz": (rahmen(FLACH, "FL", [[0, 0], [30, 0]], ecke="none"), [zeile(1, "FL", "30,0", "0° / 0°", "")]),
    "spiegelkoerper": (rahmen(QUADRAT, "QR", STAB, ecke="none") + schnitt("XY", RECHTS_XY_ZU, "A")
                       + [k("solid.mirror", bodies=["QR"], plane={"origin": [0, 200, 0], "normal": [0, 1, 0]})], [
        zeile(2, "QR", "500,0", "0° / 45,0°", "")]),
    "ohne_zeichnung": (rahmen(QUADRAT, "QR", STAB, ecke="none"), "noch keine Zeichnung"),
}


def vergleiche(name, d, fehler, soll):
    if isinstance(soll, str) and soll not in ("seiten", "unp", "getrennt"):
        return (d is None and soll in fehler), fehler[:300]
    if d is None:
        return False, fehler[:900]
    ist = [z[1:] for z in d["result"]["zeilen"]]
    if soll == "unp":
        # Je nach Lage des Profils läuft der Schnitt über den Steg (Spiegelteile) oder über die Flansche.
        steg = [["1", "610,0", "Schräge auf 220er-Seite, links/rechts im Modell prüfen, andere Ausführung – Modell prüfen"]] * 2
        flansch = [["1", "540,0", "Schräge auf 80er-Seite, Spitze am Steg"], ["1", "540,0", "Schräge auf 80er-Seite, Spitze an den Flanschenden"]]
        return sorted([z[0], z[2], z[4]] for z in ist) == (steg if any("220er" in z[4] for z in ist) else flansch), ist
    if soll == "getrennt":
        return len(ist) == 2 and all(z[0] == "1" and "links/rechts" in z[4] for z in ist), ist
    if soll == "seiten":
        return sorted((z[0], z[2], z[4]) for z in ist) == [("1", "520,0", "Schräge auf 40er-Seite"), ("1", "530,0", "Schräge auf 60er-Seite")], ist
    if name in ("verdreht", "rundrohr_spitze_1", "rundrohr_spitze_2"):
        ist = [[t.replace("+90", "±90").replace("−90", "±90") for t in z] for z in ist]
    return ist == soll, ist


def fall(name, hash_):
    schritte, soll = FAELLE[name]
    vor = schritte + ([] if name == "ohne_zeichnung" else ZEICHNUNG)
    d, f = lauf.cli(vor + [lauf.schritt({"platz": "oben_links"}, hash_)])
    return name, *vergleiche(name, d[-1] if d else None, f, soll)


HUELLE = {"huelle_parallel": (0, 0, "parallel"), "huelle_gegengleich": (0, 180, "gegengleich"),
          "huelle_verdreht_90": (90, 0, "verdreht +90°"), "huelle_raeumlich": (25, -50, "verdreht +75°")}


def huelle(name, hash_):
    """Zweitweg: alle Profilarten längs X, beidseits schräg geschnitten; Sägelänge gegen das Hüllmaß von SolidCraft."""
    rechts, links, lage = HUELLE[name]
    s = []
    for i, (n, profil) in enumerate(ALLE.items()):
        y = 400 * i
        s += rahmen(profil, n, [[0, y], [700, y]], ecke="none", skizze=f"S{i}")
        s += schraeg(rechts, f"R{i}", n, True, y) + schraeg(links, f"L{i}", n, False, y)
    d, f = lauf.cli(s + ZEICHNUNG + [k("inspect.measure"), lauf.schritt({"platz": "oben_links"}, hash_)])
    if d is None:
        return name, False, f[:900]
    soll = {b["name"]: b["bbox"]["max"][0] - b["bbox"]["min"][0] for b in d[-2]["bodies"]}
    ist = {z[2]: z for z in d[-1]["result"]["zeilen"]}
    schlecht = []
    for n in ALLE:
        z = ist.get(n)
        gut = z and z[1] == "1" and z[3] and abs(float(z[3].replace(",", ".")) - soll[n]) <= 0.0501
        gut = gut and z[4] == "45,0° / 45,0°" and z[5].split(",")[0] == lage and "Querschnitt" not in z[5]
        if not gut:
            schlecht.append([n, round(soll[n], 3), z])
    return name, not schlecht and len(ist) == len(ALLE), schlecht


def spitze(hash_):
    """Zweitweg für „Spitze am/an …“: Sägelänge minus Volumen/Querschnitt = Abstand der Spitze vom Schwerpunkt."""
    schlecht, gesehen = [], set()
    for profil, nah, fern in ((UNP220, "Spitze am Steg", "Spitze an den Flanschenden"),
                              (ALLE["L100x50x8"], "Spitze an der Ferse", "Spitze am Schenkelende")):
        for grad in (0, 90, 180, 270):
            s = rahmen(profil, "P", [[100, 0], [900, 0]], ecke="none") + schraeg(grad, "A", "P", True)
            d, f = lauf.cli(s + ZEICHNUNG + [k("inspect.measure"), k("frame.profile.properties", profile=profil), lauf.schritt({"platz": "oben_links"}, hash_)])
            if d is None:
                return "spitze", False, f[:900]
            z = d[-1]["result"]["zeilen"][0]
            breite = float(re.search(r"auf (\d+)er-Seite", z[5]).group(1))
            abstand = float(z[3].replace(",", ".")) - d[-3]["bodies"][0]["volume_mm3"] / d[-2]["area"]
            anteil = abstand / breite
            soll = None if abs(anteil - 0.5) < 0.01 else nah if anteil < 0.5 else fern
            ist = next((t for t in (nah, fern) if t in z[5]), None)
            gesehen.add(ist)
            if soll != ist or "links/rechts" not in z[5] and ("Ferse" in nah or ist is None):
                schlecht.append([grad, round(abstand, 2), breite, z[5]])
    return "spitze", not schlecht and len(gesehen) == 5, schlecht or sorted(map(str, gesehen))


def strichzahl(datei, zid, blatt, symbol):
    """Zweitweg: wie viele Linien verschwinden aus der DXF des Blatts, wenn nur das Symbol gelöscht wird?"""
    with tempfile.TemporaryDirectory() as t:
        mit, ohne = Path(t) / "mit.dxf", Path(t) / "ohne.dxf"
        d, f = lauf.cli([k("drawing.open", drawing=zid), k("drawing.export", sheet=blatt, format="dxf", path=mit.as_posix()),
                         k("drawing.symbol.delete", symbol=symbol, placements="delete"),
                         k("drawing.export", sheet=blatt, format="dxf", path=ohne.as_posix())], datei)
        if d is None:
            raise SystemExit(f"strichzahl: {f[:600]}")
        import ezdxf
        zahl = lambda p: sum(1 for e in ezdxf.readfile(p).modelspace() if e.dxftype() in ("LINE", "LWPOLYLINE", "POLYLINE"))
        return zahl(mit) - zahl(ohne)


def ersetzen(hash_):
    """Zwei Läufe hintereinander plus ein Lauf nach einer Maßänderung: es bleibt genau eine Tabelle."""
    s = rahmen(QUADRAT, "QR", RECHTECK, True) + ZEICHNUNG
    for p in ("oben_links", "unten_links", "oben_links"):
        s += [lauf.schritt({"platz": p}, hash_), k("drawing.list"), k("storage.get", plugin="schweissliste")]
    d, f = lauf.cli(s)
    if d is None:
        return "ersetzen", False, f[:900]
    # IDs sind je Lauf neu: das gespeicherte Ergebnis in einem zweiten Aufruf lesen.
    with tempfile.TemporaryDirectory() as t:
        datei = Path(t) / "e.sc"
        d, f = lauf.cli(s, extra=["--save", str(datei)])
        if d is None:
            return "ersetzen", False, f[:900]
        zid = d[-2]["drawings"][0]["id"]
        tab = d[-1]["document"]["tabellen"][zid]
        d2, f = lauf.cli([k("drawing.open", drawing=zid)]
                         + [k("drawing.note.inspect", note=n) for n in tab["notizen"]], datei)
        linien = d2 and strichzahl(datei, zid, d2[0]["sheets"][0]["id"], tab["symbol"])
    if d2 is None:
        return "ersetzen", False, f[:900]
    notizen = sum(len(b["notes"]) for b in d2[0]["sheets"])
    einmal = [s["id"] for s in d2[0]["symbols"]] == [s["symbol"] for s in d2[0]["placed_symbols"]] == [tab["symbol"]]
    meldungen = [x["result"]["meldung"] for x in d if isinstance(x, dict) and isinstance(x.get("result"), dict) and "meldung" in x["result"]]
    # 3 Zeilen samt Kopf: 4 waagrechte + 9 senkrechte Linien, 8 Spalten + Fußnote
    ok = einmal and notizen == 9 and linien == 13 and "neu angelegt" in meldungen[0] and all("ersetzt" in m for m in meldungen[1:])
    # Steht auf dem Blatt wirklich, was das Plugin zurückmeldet?
    r = d[-3]["result"]
    soll = ["\n".join([r["kopf"][s]] + [z[s] or "\u00a0" for z in r["zeilen"]]) for s in range(8)]
    ok = ok and [n["text"] for n in d2[1:9]] == soll
    return "ersetzen", ok, [notizen, linien, meldungen]


def sprache(hash_):
    """Ohne Angabe gilt die zuletzt benutzte Sprache, auch in einer anderen Konstruktion; beim allerersten Mal Englisch."""
    s = rahmen(QUADRAT, "QR", RECHTECK, True) + ZEICHNUNG
    ohne = lauf.schritt({}, hash_)
    del ohne["params"]["params"]["sprache"]
    # Nur die Felder der gewählten Sprache zählen: links oben bzw. rechts oben.
    beide = {"platz": "oben_links", "platz_en": "oben_rechts"}
    ist, ecken = [], []
    with tempfile.TemporaryDirectory() as t:
        for schritt, ordner in ((lauf.schritt({"sprache": "de", **beide}, hash_), t), (ohne, t), (ohne, None),
                                (lauf.schritt({"sprache": "en", **beide}, hash_), t), (ohne, t)):
            d, f = lauf.cli([*s, schritt], einstellungen=ordner)
            if d is None:
                return "sprache", False, f[:900]
            r = d[-1]["result"]
            ist.append([r["kopf"][3], r["zeilen"][0][3], r["meldung"].split()[0]])
            ecken.append(r["ecke_mm"])
    # Mittellinie 800 plus zweimal halbe Rohrbreite
    de, en = ["Sägelänge", "840,0", "Tabelle"], ["Cut length", "840.0", "Table"]
    lage = ecken[0] == [15, 282] and ecken[3][0] > 100 and ecken[3][1] == 282 and all(e[1] < 200 for e in (ecken[1], ecken[2], ecken[4]))
    return "sprache", ist == [de, de, en, en, en] and lage, [ist, ecken]


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    wahl = sys.argv[1:] or [*HUELLE, *FAELLE, *EINZELN]
    hash_ = lauf.freigabe()
    with ThreadPoolExecutor(3) as pool:
        ergebnisse = list(pool.map(lambda n: EINZELN[n](hash_) if n in EINZELN else huelle(n, hash_) if n in HUELLE else fall(n, hash_), wahl))
    for name, ok, ist in ergebnisse:
        print("OK " if ok else "ABW", name, "" if ok else f"\n     ist: {ist}")
    gut = sum(1 for e in ergebnisse if e[1])
    print(f"{gut} von {len(ergebnisse)} in Ordnung")
    print(f"### exit: {0 if gut == len(ergebnisse) else 1}")
    sys.exit(0 if gut == len(ergebnisse) else 1)


EINZELN = {"ersetzen": ersetzen, "spitze": spitze, "sprache": sprache}

if __name__ == "__main__":
    main()
