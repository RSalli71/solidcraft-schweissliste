# Entwicklung (interne Notizen)

## Aufbau

- `src/mass.rs` Messlogik, `src/liste.rs` Zusammenfassen, Tabelle, Dialog, Manifest,
  `src/nummern.rs` Ansicht, Verdeckung und Platz der Positionsnummern, `src/sprache.rs` Deutsch/Englisch, `src/lib.rs` Wasm-Anbindung.
- `werkzeug/paket_bauen.py` baut `paket/schweissliste.zip`; `werkzeug/probe.py` misst das Paket ohne
  Installation an Prüfrahmen mit bekannten Maßen; `werkzeug/lauf.py <kopie.sc>` lässt es auf einer Kopie laufen;
  `werkzeug/installieren.py` installiert (App danach neu starten);
  `werkzeug/titelbild.py` erzeugt `docs/cover.png` aus einem erfundenen Tischgestell,
  `werkzeug/dialogbild.py` am selben Gestell `docs/dialog.png` und `docs/dialog.de.png` (nach Änderungen am Dialog neu aufnehmen),
  `werkzeug/workshopbild.py` das Cover `docs/workshop-cover.png` für die Karte im Workshop.
- `werkzeug/fensterprobe.py <kopie.sc>` startet das Paket in einem eigenen SolidCraft-Fenster aus dem Modell heraus.
  **Nach jeder Änderung fahren:** `probe.py` läuft ohne Fenster und merkt Sperren der App nicht.
- Die Linien sind ein Zeichnungssymbol „Stückliste Schweißteil“, die Texte acht Notizen plus Fußnote, jede Positionsnummer eine Notiz mit Anker an einer Rohrkante. Ihre IDs liegen in der Konstruktion (`storage@0.1`), gelöscht wird nur Eigenes.

## Gemessene Eigenheiten (SolidCraft 0.71.0)

- SolidCraft sagt einem Plugin nicht, in welcher Sprache es läuft, und der Dialog-Hook darf keine Feldtitel ändern.
  Darum hat jede Sprache ihren eigenen Feldsatz (`platz` / `platz_en` …), und `sprache` blendet den anderen aus.
  Die Wahl steht in der Konstruktion und je Benutzer (`user-storage@0.1`). Beim allerersten Aufruf ist Englisch gewählt.
- Feldtitel und Auswahltexte, die SolidCraft in `assets/locales/en.json` selbst hat (Groß/klein egal), zeigt es in der
  Sprache der Oberfläche. Im englischen Dialog standen so „Zeichnung“ und „Unten links“. Neue Texte dagegen abgleichen.
- Benutzereinstellungen schreibt SolidCraft erst nach dem Lauf. Hält ein anderer Lauf die Sperre oder ist
  `plugin-user-data/schweissliste.json` beschädigt, verwirft es den ganzen Lauf samt Tabelle.
- Die Beschreibung im Manifest darf höchstens 240 Zeichen haben (`plugin.check`).
- Ein Wasm aus `cargo build` enthält Quellpfade mit dem Benutzernamen. `paket_bauen.py` ersetzt sie und bricht ab,
  wenn doch einer im Paket steht.
- Ein Plugin-Lauf darf `drawing.*` aufrufen und aufs Blatt schreiben.
- `drawing.sketch.create` geht in der App nur im Arbeitsbereich „Zeichnung“, ohne Fenster dagegen immer.
  Notizen und Symbole (`drawing.symbol.*`) gehen auch aus dem Modell.
- Der Dialog-Hook läuft als Lese-Eintrag; schon `drawing.list` wird dort als „edit command“ abgewiesen, und
  ein einziger abgewiesener Befehl lässt den ganzen Lauf scheitern. Darum gibt es keine Auswahlliste der Blätter.
- Notizen an einer Ansicht führt `drawing.open` unter `sheets[].views[].notes`, nicht unter `sheets[].notes`.
- `drawing.view.inspect`: Die Achsen (`direction`) kommen ohne die Drehung der Ansicht, die Ausdehnung mit ihr.
- `drawing.balloon.add` braucht Komponenten, ein Symbol am Anker zeichnet keine Bezugslinie; eine Notiz am Kantenanker schon.
- Exemplare heißen in `inspect.measure` „Rohr (3) (Rohr (3):2)“, in der Ansicht „Rohr (3)“ mit `path`.
- `runtime.limits` verlangt auch `memory_mib`, sonst lehnt `plugin.check` das Manifest ab.

## Prüfstand 26.12.2026 (Plugin 0.1.0, SolidCraft 0.71.0)

- Rust-Tests 50/50, Messprobe am installierten Stand 40/40, Fensterprobe aus dem Modell in Ordnung
  (Rotprobe: die Fassung mit Blattskizze scheitert dort mit derselben Meldung wie in der App).
- Positionsnummern an einer echten Zeichnung, zwei Tischgestellen, einem Rundrohrrahmen und einem doppelt
  gesetzten Rohr (auch mit verstecktem Exemplar): jede Nummer am richtigen Körper. Unabhängiges Review 26.12.2026: Verdeckte Rohre
  bekamen einen Pfeil auf das Rohr davor, dazu vier kleinere Befunde; alle behoben bis auf die Meldung
  „zuerst Tabelle entfernen“ (oben beschrieben). Die Korrekturen hat danach kein zweiter Prüfer gelesen.
- Zweisprachigkeit: Tabellen der Fassung davor werden mit gleichen Zeilen am gleichen Platz ersetzt. Unabhängiges Review
  26.12.2026, Befunde behoben; die Korrekturen hat kein zweiter Prüfer gelesen. Englischer Dialog in der App gesehen, fünf von
  SolidCraft übersetzte Texte danach ersetzt.
- Zweitweg Länge: zehn Profilarten, je vier Schnittpaare, gegen das Hüllmaß von SolidCraft (Toleranz 0,05 mm).
- Zweitweg Spitzenlage bei U und Winkel: über Volumen, Querschnitt und Schwerpunkt.
- Rotproben: Vollkreis statt Bogen, Drehlage, Profilzuordnung, Sollfläche, Schnittseite, Lage der Bohrung,
  Symmetrie bei UNP und HEB, Spitzenlage, Sattelkante, Normgröße, Spiegelhinweis, viele Querschnitte – alle gemeldet.
- Knopf und Dialog in der App gesehen, der erste Lauf scheiterte an der Blattskizze (behoben).
- Vom Benutzer am 26.12.2026 abgenommen: zuerst die Tabelle, dann die Positionsnummern. Zu „Tabelle entfernen“, Dialog ohne Vorschau,
  Schriftgröße, Fußnote und Schriftfeld-Meldung gibt es keine eigene Rückmeldung.
- Noch nicht geprüft: mehrere Blätter an einer echten Zeichnung; Verschieben der Nummern mit der Maus (laut Quelltext von SolidCraft möglich).

## Veröffentlichen (Stand 26.12.2026: 0.1.0 auf GitHub und im SolidCraft Workshop)

- Eintrag: https://workshop.solidcraft.io/plugin/rsalli71/schweissliste (Stufe „Unverified“).
- Offen: Alle Messungen stammen von SolidCraft 0.71.0; mit 0.73.0 ist das Plugin nicht getestet.

- Lizenz MIT (entschieden 26.12.2026). `paket_bauen.py` legt `LICENSE` und `THIRD-PARTY-LICENSES.txt` ins Paket.
- Laut Workshop-Doku übernimmt er neue Releases von selbst (etwa alle 30 Minuten; noch nicht erprobt). Beschreibung und Bilder derselben
  Version holt „Refresh from GitHub“ auf der Plugin-Seite vom Branch `main`; Berechtigungen, Lizenz und Paket brauchen eine neue Version.
- Das Cover ist über „Upload Cover“ hochgeladen und bleibt bei neuen Versionen; es steht deshalb nicht in `solidcraft-workshop.json`.
- Bilder der README zeigt der Workshop nur, wenn sie in `solidcraft-workshop.json` als `image` stehen; Links dort voll ausschreiben.
- `settings` in den Berechtigungen heißt „Programmeinstellungen lesen und ändern“ und wird für `user-storage` nicht gebraucht.
- Release mit Tag `v<Version>` und dem Paket als `schweissliste-<Version>.zip`; Version in `Cargo.toml` und
  `solidcraft-workshop.json` gleich halten. Die `id` lässt sich nicht mehr ändern.
