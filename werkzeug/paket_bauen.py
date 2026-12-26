"""Baut das Plugin-Paket: Rust nach wasm32, Komponente, plugin.json, Zip.

Aufruf:  python werkzeug/paket_bauen.py
Ergebnis: paket/schweissliste.zip (darin schweissliste/plugin.json + schweissliste.wasm)
Pfade des Benutzerordners werden aus dem Wasm herausgehalten (und das wird geprüft).
Braucht cargo und wasm-tools im PATH (~/.cargo/bin).
"""
import json
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")

WURZEL = Path(__file__).resolve().parent.parent
PAKET = WURZEL / "paket"
ID = "schweissliste"


def lauf(*befehl, **umgebung):
    print("> " + " ".join(befehl), flush=True)
    r = subprocess.run(befehl, cwd=WURZEL, env={**os.environ, **umgebung})
    if r.returncode != 0:
        print(f"FEHLER: Exit {r.returncode}", file=sys.stderr)
        sys.exit(r.returncode)


def fremde_lizenzen():
    """Lizenztexte aller Bibliotheken, die im Wasm stecken; bricht ab, wenn zu einer keiner da ist."""
    def ausgabe(*befehl):
        return subprocess.run(befehl, cwd=WURZEL, capture_output=True, text=True, encoding="utf-8", check=True).stdout
    ziel = "wasm32-unknown-unknown"
    drin = {tuple(z.split()[:2]) for z in ausgabe("cargo", "tree", "--target", ziel, "-e", "normal,no-proc-macro", "--prefix", "none").splitlines()}
    teile = []
    for p in sorted(json.loads(ausgabe("cargo", "metadata", "--format-version", "1", "--filter-platform", ziel))["packages"], key=lambda p: p["name"]):
        if p["name"] == ID or (p["name"], "v" + p["version"]) not in drin:
            continue
        texte = sorted(f for f in Path(p["manifest_path"]).parent.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING")))
        if not texte:
            print(f"FEHLER: {p['name']} ohne Lizenztext", file=sys.stderr)
            sys.exit(1)
        # Bei Wahlmöglichkeit gilt MIT.
        texte = [f for f in texte if "MIT" in f.name.upper()] or texte
        teile.append(f"{p['name']} {p['version']} ({p['license']})\n\n" + "\n\n".join(f.read_text(encoding="utf-8").strip() for f in texte))
    print("Fremde Bausteine:", ", ".join(t.split(" (")[0] for t in teile))
    kopf = "Libraries compiled into schweissliste.wasm. The Rust standard library (MIT OR Apache-2.0, https://github.com/rust-lang/rust)\nand the SolidCraft plugin interface (MIT OR Apache-2.0, https://github.com/tangency-labs/solidcraft) are also used.\n"
    return ("\n" + "=" * 80 + "\n").join([kopf, *teile]) + "\n"


def main():
    for prog in ("cargo", "wasm-tools"):
        if shutil.which(prog) is None:
            print(f"FEHLER: {prog} nicht im PATH", file=sys.stderr)
            sys.exit(1)
    lauf("cargo", "test", "--lib", "--quiet")
    # Fehlermeldungen im Wasm nennen sonst die Quellpfade unter C:\\Users\\<Name>. Die Variable trennt mit \\x1f,
    # darum stört ein Leerzeichen im Benutzernamen nicht.
    lauf("cargo", "build", "--lib", "--release", "--target", "wasm32-unknown-unknown",
         CARGO_ENCODED_RUSTFLAGS=f"--remap-path-prefix={Path.home()}=home")
    kern = WURZEL / "target" / "wasm32-unknown-unknown" / "release" / "schweissliste.wasm"
    ordner = PAKET / ID
    if ordner.exists():
        shutil.rmtree(ordner)
    ordner.mkdir(parents=True)
    wasm = ordner / f"{ID}.wasm"
    lauf("wasm-tools", "component", "new", str(kern), "-o", str(wasm))
    lauf("wasm-tools", "validate", str(wasm))
    lauf("cargo", "run", "--quiet", "--bin", "manifest", "--", str(ordner / "plugin.json"))
    groesse = (ordner / "plugin.json").stat().st_size
    if groesse > 16 * 1024:
        print(f"FEHLER: plugin.json hat {groesse} Bytes, Grenze 16 KiB", file=sys.stderr)
        sys.exit(1)
    icons = WURZEL / "icons"
    if icons.is_dir():
        shutil.copytree(icons, ordner / "icons")
    (ordner / "THIRD-PARTY-LICENSES.txt").write_text(fremde_lizenzen(), encoding="utf-8", newline="\n")
    for f in ordner.rglob("*"):
        inhalt = f.read_bytes().lower() if f.is_file() else b""
        for wort in (Path.home().name, "\\users\\", "/users/"):
            if wort.lower().encode() in inhalt:
                print(f"FEHLER: {f.name} enthält {wort!r}", file=sys.stderr)
                sys.exit(1)
    shutil.copy(WURZEL / "LICENSE", ordner)  # nach der Prüfung: Hier steht der Name mit Absicht
    zip_pfad = PAKET / f"{ID}.zip"
    with zipfile.ZipFile(zip_pfad, "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(ordner.rglob("*")):
            if f.is_file():
                z.write(f, f"{ID}/{f.relative_to(ordner).as_posix()}")
    print(f"plugin.json {groesse} Bytes, wasm {wasm.stat().st_size} Bytes")
    print(f"Paket: {zip_pfad}")
    print("### fertig")


if __name__ == "__main__":
    main()
