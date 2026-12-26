"""Startet das gebaute Paket OHNE Installation auf einer Konstruktion und liefert die Antworten.

Aufruf:  python werkzeug/lauf.py <kopie.sc> [<params-json-datei>] [--save <ziel.sc>] [--png <bild.png>]
Schreibt nur die mit --save/--png genannten Dateien. Immer mit Kopien arbeiten, nie mit dem Original.
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

WURZEL = Path(__file__).resolve().parent.parent
CLI = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "SolidCraft" / "solidcraft-cli.exe"
# SCHWEISSLISTE_PAKET: anderer Paketordner, z. B. der installierte Stand.
PAKET = Path(os.environ.get("SCHWEISSLISTE_PAKET") or WURZEL / "paket" / "schweissliste")


def cli(schritte, eingabe=None, extra=(), zeit=55, einstellungen=None):
    """Führt eine Befehlsliste aus; gibt (Ergebnisliste oder None, Fehlertext) zurück."""
    with tempfile.TemporaryDirectory() as t:
        s, o = Path(t) / "s.json", Path(t) / "o.json"
        s.write_text(json.dumps(schritte, ensure_ascii=False), encoding="utf-8")
        # Eigene Einstellungen: Das Plugin merkt sich die Sprache je Benutzer, das soll keine Probe ändern.
        r = subprocess.run([str(CLI), "run", str(s), *(["--in", str(eingabe)] if eingabe else []), "--results",
                            "--json-out", str(o), "--quiet", *extra],
                           capture_output=True, text=True, encoding="utf-8", timeout=zeit,
                           env={**os.environ, "SOLIDCRAFT_SETTINGS_DIR": str(einstellungen or t)})
        d = json.loads(o.read_text(encoding="utf-8")) if o.exists() else None
        if r.returncode or not isinstance(d, list):
            return None, (json.dumps(d, ensure_ascii=False) if d else "") + r.stderr
        return d, ""


def freigabe():
    d, f = cli([{"command": "plugin.check", "params": {"path": PAKET.as_posix()}}])
    if d is None or not d[0].get("ok"):
        raise SystemExit(f"plugin.check: {json.dumps(d, ensure_ascii=False)} {f}")
    if d[0].get("problems"):
        print("plugin.check meldet:", json.dumps(d[0]["problems"], ensure_ascii=False))
    return d[0]["approval"]


def schritt(params, hash_=None):
    return {"command": "plugin.run", "params": {"path": PAKET.as_posix(), "approval": hash_ or freigabe(),
                                                "entry": "stueckliste", "params": {"sprache": "de", **params}}}


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    a = sys.argv[1:]
    wert = lambda n: a[a.index(n) + 1] if n in a else None
    frei = [x for i, x in enumerate(a) if not x.startswith("--") and (i == 0 or not a[i - 1].startswith("--"))]
    params = json.loads(Path(frei[1]).read_text(encoding="utf-8")) if len(frei) > 1 else {}
    s = [schritt(params)]
    if wert("--png"):
        s += [{"command": "drawing.list", "params": {}}]
        d, f = cli([{"command": "drawing.list", "params": {}}], frei[0])
        zid = d[0]["drawings"][0]["id"]
        d, f = cli([{"command": "drawing.open", "params": {"drawing": zid}}], frei[0])
        s += [{"command": "drawing.open", "params": {"drawing": zid}},
              {"command": "drawing.export", "params": {"sheet": d[0]["sheets"][0]["id"], "format": "png", "dpi": 130,
                                                       "path": Path(wert("--png")).resolve().as_posix()}}]
    d, f = cli(s, frei[0], ["--save", wert("--save")] if wert("--save") else [])
    if d is None:
        print("FEHLER", f[:3000])
        sys.exit(1)
    print(json.dumps(d[0], ensure_ascii=False, indent=1))
    print("### fertig:", len(d), "Schritte")


if __name__ == "__main__":
    main()
