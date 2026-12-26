"""Prüft das gebaute Paket in einem echten SolidCraft-Fenster, gestartet aus dem Modell wie über den Knopf.

Aufruf:  python werkzeug/fensterprobe.py <konstruktion.sc mit einer Zeichnung> [<bild.png>]
Warum: In der App gelten Sperren, die ohne Fenster nicht greifen (eine Blattskizze geht nur im Arbeitsbereich
„Zeichnung“). probe.py merkt davon nichts. Hier öffnet sich kurz ein EIGENES Fenster mit einer Kopie der Datei,
eigenen Einstellungen, eigenem Port und Zufallsschlüssel; offene Fenster des Benutzers bleiben unberührt.
"""
import json
import os
import queue
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

PROG = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "SolidCraft"
# SCHWEISSLISTE_PAKET: anderer Paketordner, z. B. der installierte Stand.
PAKET = Path(os.environ.get("SCHWEISSLISTE_PAKET") or Path(__file__).resolve().parent.parent / "paket" / "schweissliste")


class Fenster:
    def __init__(self, vorlage, ordner, ansicht="model", erlaubt=()):
        ordner = Path(os.path.realpath(ordner))  # Kurzpfade (NAME~1) lehnt die Ordnerprüfung von SolidCraft ab
        for d in ("settings", "local", "roaming", "control"):
            (ordner / d).mkdir()
        datei = ordner / "probe.sc"
        shutil.copy(vorlage, datei)
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        self.port, self.token = port, secrets.token_hex(32)
        env = dict(os.environ, SOLIDCRAFT_SETTINGS_DIR=str(ordner / "settings"), LOCALAPPDATA=str(ordner / "local"),
                   APPDATA=str(ordner / "roaming"), SOLIDCRAFT_CONTROL_DIR=str(ordner / "control"),
                   SOLIDCRAFT_CONTROL_TOKEN=self.token)
        self.m, self.n, self.q = None, 0, queue.Queue()
        self.p = subprocess.Popen([str(PROG / "solidcraft.exe"), "--new-instance", "--control", str(port), "--view", ansicht, str(datei)],
                                  env=env, cwd=str(ordner))
        ende = time.time() + 30
        while True:
            try:
                socket.create_connection(("127.0.0.1", port), 0.5).close()
                break
            except OSError:
                if time.time() > ende:
                    self.zu()
                    raise SystemExit("FEHLER: Das Fenster nimmt keine Verbindung an.")
                time.sleep(0.3)
        self.m = subprocess.Popen([str(PROG / "solidcraft-cli.exe"), "mcp", "--connect", f"127.0.0.1:{port}", "--allow-path", str(PAKET),
                                   "--allow-path", str(ordner), *(x for e in erlaubt for x in ("--allow-path", str(e)))], env=env, cwd=str(ordner), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        threading.Thread(target=lambda: [self.q.put(z) for z in self.m.stdout], daemon=True).start()
        self.ruf("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "probe", "version": "1"}})
        self.m.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        self.m.stdin.flush()

    def ruf(self, methode, params, zeit=40):
        self.n += 1
        self.m.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": methode, "params": params}) + "\n")
        self.m.stdin.flush()
        ende = time.time() + zeit
        while True:
            a = json.loads(self.q.get(timeout=max(0.1, ende - time.time())))
            if a.get("id") == self.n:
                return a

    def befehl(self, name, **params):
        r = self.ruf("tools/call", {"name": "call_command", "arguments": {"id": name, "params": params}})
        text = "\n".join(c.get("text", "") for c in r.get("result", {}).get("content", [])) or json.dumps(r.get("error"))
        if "error" in r or r["result"].get("isError"):
            raise RuntimeError(f"{name}: {text[:600]}")
        return json.loads(text)

    def zu(self):
        """Beendet nur die selbst gestarteten Prozesse samt Kindern."""
        for p in (self.m, self.p):
            if p:
                subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)


def notizen(o):
    """Alle Notizen der Zeichnung; die an einer Ansicht stehen bei der Ansicht."""
    return [n for b in o["sheets"] for q in (b, *b["views"]) for n in q["notes"]]


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    fehler = []
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
        f = Fenster(sys.argv[1], t)
        try:
            c = f.befehl("plugin.check", path=PAKET.as_posix())
            zeichnung = f.befehl("drawing.list")["drawings"][0]["id"]
            for platz, wort in (("unten_links", ""), ("oben_links", "ersetzt")):
                r = f.befehl("plugin.run", path=PAKET.as_posix(), approval=c["approval"], entry="stueckliste", params={"sprache": "de", "platz": platz})["result"]
                print(platz, "→", r["meldung"])
                for z in r["zeilen"]:
                    print("   ", " | ".join(z))
                if wort not in r["meldung"]:
                    fehler.append(f"{platz}: {r['meldung']}")
                if f.befehl("drawing.list")["drawings"][0]["open"]:
                    fehler.append(f"{platz}: Zeichnung blieb offen, das Modell war vorher zu sehen")
            o = f.befehl("drawing.open", drawing=zeichnung)
            zahl = [len(notizen(o)), len(o["symbols"]), len(o["placed_symbols"])]
            print("Texte, Symbole, gesetzt:", zahl)
            # 9 Texte der Tabelle, dazu je Teil eine Positionsnummer mit Pfeil auf eine Kante genau dieses Teils
            teile = {z[0]: int(z[1]) for z in r["zeilen"]}
            if zahl != [9 + sum(teile.values()), 1, 1]:
                fehler.append(f"Texte/Symbole {zahl}, Teile {teile}")
            bild = o["sheets"][0]["id"]
            ziele = {}
            for n in notizen(o):
                n = f.befehl("drawing.note.inspect", note=n)
                if "edge" in n["record"]["anchor"]:
                    ziele.setdefault(n["text"], []).append(n["record"]["anchor"]["edge"]["edge"]["body"])
                    if n["status"] != "ok" or not n["layout"]["leaders"]:
                        fehler.append(f"Nummer {n['text']} ohne Pfeil: {n['status']}")
            print("Nummern:", ziele)
            if {k: len(v) for k, v in ziele.items()} != {chr(0x2460 + int(p) - 1): n for p, n in teile.items()} or len({b for v in ziele.values() for b in v}) != sum(teile.values()):
                fehler.append(f"Nummern {ziele} passen nicht zu den Stückzahlen {teile}")
            if len(sys.argv) > 2:
                ziel = Path(os.path.realpath(t)) / "blatt.png"
                f.befehl("drawing.export", sheet=bild, format="png", dpi=130, path=ziel.as_posix())
                shutil.copy(ziel, sys.argv[2])
            # Entfernen, nachdem die Texte schon von Hand gelöscht sind: Die Linien müssen auch weg.
            for n in notizen(o):
                f.befehl("drawing.note.delete", note=n)
            f.befehl("drawing.close")
            gross = {"schrift": "3.5", "fussnote": False, "nummern": "raumbild"}
            for platz, soll, mehr in (("entfernen", [0, 0, 0], {}), ("oben_links", [8 + sum(teile.values()), 1, 1], gross), ("entfernen", [0, 0, 0], {})):
                r = f.befehl("plugin.run", path=PAKET.as_posix(), approval=c["approval"], entry="stueckliste", params={"sprache": "de", "platz": platz, **mehr})["result"]
                o = f.befehl("drawing.open", drawing=zeichnung)
                if mehr:
                    n = f.befehl("drawing.note.inspect", note=o["sheets"][0]["notes"][0])
                    if f'"cap_mm": {mehr["schrift"]}' not in json.dumps(n):
                        fehler.append(f"Schriftgröße {mehr['schrift']} nicht in {json.dumps(n)[:300]}")
                    if len(sys.argv) > 2:
                        ziel = Path(os.path.realpath(t)) / "gross.png"
                        f.befehl("drawing.export", sheet=bild, format="png", dpi=130, path=ziel.as_posix())
                        shutil.copy(ziel, Path(sys.argv[2]).with_suffix(".gross.png"))
                f.befehl("drawing.close")
                zahl = [len(notizen(o)), len(o["symbols"]), len(o["placed_symbols"])]
                print(platz, "→", r["meldung"], zahl)
                if zahl != soll:
                    fehler.append(f"{platz}: {zahl} statt {soll}")
            # Englisch, dann ohne jede Angabe: Der Dialog-Hook schlägt die letzte Wahl vor.
            for schritt, params in (("englisch", {"sprache": "en", "platz_en": "oben_links"}), ("gemerkt", {})):
                r = f.befehl("plugin.run", path=PAKET.as_posix(), approval=c["approval"], entry="stueckliste", params=params)["result"]
                print(schritt, "→", r["meldung"], r["ecke_mm"])
                if not r["meldung"].startswith("Table with") or r["kopf"][3] != "Cut length":
                    fehler.append(f"{schritt}: {r['meldung']}")
        except (RuntimeError, queue.Empty) as e:
            fehler.append(str(e) or "keine Antwort vom Fenster")
        finally:
            f.zu()
            time.sleep(1)
    print("FEHLER: " + "; ".join(fehler) if fehler else "Fensterprobe in Ordnung")
    print(f"### exit: {1 if fehler else 0}")
    sys.exit(1 if fehler else 0)


if __name__ == "__main__":
    main()
