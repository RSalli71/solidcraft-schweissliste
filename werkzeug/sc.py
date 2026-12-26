"""Ruft solidcraft-cli exec mit einem Befehl und JSON-Parametern auf.

Aufruf:  python werkzeug/sc.py <befehl> '<json>' [--keep]
--keep setzt --keep-plugin-approvals (Freigaben bleiben zwischen Läufen erhalten).
Gibt die Antwort aus; Exit-Code wie die CLI.
"""
import os
import subprocess
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")

cli = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "SolidCraft" / "solidcraft-cli.exe"
if not cli.is_file():
    print(f"FEHLER: {cli} fehlt", file=sys.stderr)
    sys.exit(2)
args = [a for a in sys.argv[1:] if a != "--keep"]
vorne = ["--keep-plugin-approvals"] if "--keep" in sys.argv else []
r = subprocess.run([str(cli), *vorne, "exec", *args], capture_output=True, text=True, encoding="utf-8")
sys.stdout.write(r.stdout)
sys.stderr.write(r.stderr)
print(f"### exit: {r.returncode}")
sys.exit(r.returncode)
