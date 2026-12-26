"""Installiert paket/schweissliste.zip über solidcraft-cli (ersetzt eine ältere Fassung).

Aufruf:  python werkzeug/installieren.py
Erst Probelauf (liefert die Freigabe-Hashes), dann Installation mit genau diesen Hashes.
Läuft SolidCraft dabei, kennt das offene Fenster die neue Fassung erst nach einem Neustart.
"""
import json
import subprocess
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
WURZEL = Path(__file__).resolve().parent.parent
SC = [sys.executable, "-I", str(WURZEL / "werkzeug" / "sc.py")]
ZIP = "paket/schweissliste.zip"


def sc(args, keep=False):
    r = subprocess.run(SC + ["plugin.install", json.dumps(args)] + (["--keep"] if keep else []),
                       cwd=WURZEL, capture_output=True, text=True, encoding="utf-8")
    text = r.stdout
    return (text[: text.rfind("### exit")] if "### exit" in text else text), r


probe, roh = sc({"path": ZIP, "dry_run": True})
try:
    d = json.loads(probe)
except json.JSONDecodeError:
    print("Probelauf fehlgeschlagen:\n" + roh.stdout + roh.stderr)
    sys.exit(1)
print("Einträge:", d.get("entries"))
text, roh = sc({"path": ZIP, "approval": d["approval"], "archive": d["archive"], "replace": True,
                "approve": {"command_groups": [], "folders": []}}, keep=True)
if '"installed": true' not in text:
    print("Installation fehlgeschlagen:\n" + roh.stdout + roh.stderr)
    sys.exit(1)
print("installiert")
print("### fertig")
