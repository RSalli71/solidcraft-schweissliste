# Stückliste Schweißteil (SolidCraft-Plugin)

Misst alle Rohre und Profile einer Konstruktion und setzt eine Sägeliste als Tabelle auf ein
Zeichnungsblatt. Knopf „Stückliste / Cut List“ im Reiter Schweißteile (Weldments). Ab SolidCraft 0.71.0.

[English](README.md)

![Zeichnungsblatt mit Sägeliste](docs/cover.png)

## Installation

`schweissliste-<Version>.zip` unter [Releases](https://github.com/RSalli71/solidcraft-schweissliste/releases) herunterladen. In SolidCraft die Einstellungen öffnen, dort
**Plugins** (englisch: Preferences › Plugins › Install plugin…), und die Zip-Datei wählen. Neue Fassungen bietet SolidCraft auf
der Karte des Plugins an.

## Bedienung

1. Zeichnung mit mindestens einem Blatt anlegen.
2. Konstruktion öffnen, Reiter Schweißteile › Stückliste / Cut List.
3. **Sprache / Language** wählen: Deutsch oder English. Sie gilt für Dialog, Tabelle und Meldungen und wird gemerkt.
4. **Zeichnung** leer lassen, wenn es nur eine gibt (sonst Namen eintragen), **Blatt Nr.** und **Platz auf dem Blatt** wählen.
5. **Ausführen** drücken.

![Dialog mit dem Knopf im Reiter Schweißteile](docs/dialog.de.png)

Nach einer Änderung am Modell den Knopf noch einmal drücken: Die alte Tabelle wird ersetzt.
Von selbst zieht sie nicht nach. Je Zeichnung gibt es eine Tabelle.
**Schriftgröße** (1,8 / 2,5 / 3,5 / 5 mm) und **Fußnote** (Haken, eigener Text) sind wählbar und werden gemerkt.
Löschen: beim **Platz** „Tabelle entfernen“ wählen und ausführen. Von Hand gehen nur die Texte weg, die Linien
lassen sich auf dem Blatt nicht anklicken.

### Positionsnummern

Jedes Teil bekommt seine Nummer aus der Tabelle im Kreis mit Pfeil, gleiche Teile dieselbe. Wahl im Dialog:

- **Dort, wo die meisten Rohre in voller Länge liegen** (Standard): Was in dieser Ansicht verdeckt ist, bekommt
  seine Nummer in der nächsten passenden Ansicht.
- **In der isometrischen Ansicht** (oder einer anderen schrägen 3D-Ansicht): Fehlt sie auf dem Blatt, bricht der Lauf ab, bevor er etwas ändert.
- **Keine.**

Ein neuer Lauf setzt alle Nummern neu, auch von Hand verschobene; „Tabelle entfernen“ nimmt sie mit.
Grenzen: Eine Nummer kann auf einem Maß landen. Bleibt ein Teil ohne Nummer, steht die Zahl in der Meldung.
Schnitte, Details, Abwicklungen und Explosionsansichten werden nicht benutzt. Kreise gibt es bis 50, darüber steht die blanke Zahl.
Über rund 50 Teilen (je nach Zahl der Ansichten) kommt die Tabelle ohne Nummern, mit Hinweis. Ist das Modell seit einem
Lauf mit vielen Nummern stark gewachsen, verlangt die Meldung zuerst „Tabelle entfernen“.

## Spalten

| Spalte | Bedeutung |
|---|---|
| Sägelänge | von Spitze zu Spitze entlang der Rohrachse, mm |
| Schnittwinkel | Abweichung vom geraden Schnitt (0° = rechtwinklig abgesägt) |
| Lage der Schnitte | gegengleich (Trapez), parallel (Parallelogramm), verdreht ±x° (+ und − sind Spiegelteile); dazu Schnittseite und Hinweise |
| Werkstoff, kg/Stk. | leer, solange dem Körper kein Werkstoff zugewiesen ist |

Als Profil gilt, was SolidCraft mit „Rahmenprofil“ (`frame.member`) erzeugt hat. Alles andere steht mit „kein Rahmenprofil“ in der Liste, ausgeklinkte Rohre mit
„ausgeklinkt – Länge und Schnitt prüfen“; ihre Länge bleibt leer, wenn sie sich nicht sicher messen lässt.

| Hinweis | Heißt |
|---|---|
| Schräge auf 60er-Seite | Rechteckprofil: über diese Seite läuft der schräge Schnitt |
| Schnittseite im Modell prüfen | beide Breiten gleich, Seiten aber nicht (HEB 100) |
| Spitze am Steg / an den Flanschenden | U-Profil: an dieser Kante ist das Teil am längsten |
| Spitze an der Ferse / am Schenkelende | Winkelstahl: Ferse ist die Außenecke, in der die Schenkel zusammentreffen |
| links/rechts im Modell prüfen | zu diesem Zuschnitt gibt es ein Spiegelteil |
| auf Spiegelteile prüfen | mehrere bearbeitete Teile in einer Zeile: verglichen sind Größe und Lage längs, nicht links/rechts |
| schräg über Eck | Schnitt liegt parallel zu keiner Profilseite |
| Querschnitt prüfen | Querschnitt weicht vom Sollprofil ab (geschlitzt, halbiert) oder ist nicht prüfbar |
| andere Ausführung | gleiche Zeile, aber kein gleiches Teil (Spiegelteil, Bohrung an anderer Stelle) |

Ausgeblendete Körper zählen mit. Je Lauf gehen rund 105 Teile, je nach Zahl der Querschnitte (SolidCraft erlaubt 256 Befehle);
darüber bricht der Lauf mit Meldung ab und ändert nichts.

Skripte und Agenten: immer `sprache` (`de` oder `en`) angeben. Bei `de` gelten die Felder ohne `_en`, bei `en` die mit `_en`;
die anderen verwirft SolidCraft ohne Meldung.

## Lizenz

[MIT](LICENSE). Im Paket liegen auch die Lizenzhinweise der verwendeten Bibliotheken.
