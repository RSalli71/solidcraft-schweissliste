# Weldment Cut List (SolidCraft plugin)

Measures every tube and profile in a design and puts a saw list on the drawing sheet: quantity, cut length, cut angles,
material and weight, with matching item numbers on the members. Dialog, table and messages in English or German.
Needs SolidCraft 0.71.0 or later.

[Deutsch](https://github.com/RSalli71/solidcraft-schweissliste/blob/main/README.de.md)

![Drawing sheet with cut list and item numbers](docs/cover.png)

## Install

Download `schweissliste-<version>.zip` from [Releases](https://github.com/RSalli71/solidcraft-schweissliste/releases). In SolidCraft open **Preferences › Plugins**, choose
**Install plugin…** and pick the zip. SolidCraft offers new versions on the plugin's card.

## How to use it

1. Create a drawing with at least one sheet.
2. Open the design and choose **Weldments › Stückliste / Cut List**.
3. Pick **Sprache / Language**: English or Deutsch. The plugin remembers it.
4. Leave **Drawing name** empty if there is only one (otherwise enter its name), then choose **Sheet no.** and **Place on the sheet**.
5. Choose **Run**.

![Dialog with the button on the Weldments tab](docs/dialog.png)

After changing the model, run it again: the old table is replaced. It does not update by itself. Each drawing has one table.
Text height (1.8 / 2.5 / 3.5 / 5 mm) and the footnote are options and are remembered in the design.

To delete the table, choose **Remove the table** under **Place on the sheet** and run it. By hand you can only delete the
texts; the lines cannot be selected on the sheet.

## Item numbers

Every part gets its number from the table in a circle with a leader; equal parts share a number. Above item 50 the number
stands without a circle.

- **Where most members show their full length** (default): parts hidden in that view get their number in the next suitable view.
- **In the isometric view** (or another pictorial view): if the sheet has none, the run stops before changing anything.
- **No item numbers.**

A new run places all numbers again, including any you moved. A number can land on a dimension. If a part stays without a
number, the message says how many. Section, detail, flat pattern and exploded views are not used.

## Columns

| Column | Meaning |
|---|---|
| Cut length | from tip to tip along the member, in mm |
| Cut angles | deviation from a square cut (0° = cut square) |
| Cut orientation | opposed (trapezoid), parallel (parallelogram), rotated ±x° (+ and − are mirrored parts), plus the notes below |
| Material, kg each | empty until the body has a material |

A member is anything made with SolidCraft's frame member tool. Everything else is listed as "not a frame member".
Coped members are marked "coped – check length and cuts"; their length stays empty when it cannot be measured reliably.

| Note | Meaning |
|---|---|
| miter across 60 mm side | rectangular profile: the angled cut runs across this side |
| check cut side in model | both widths are equal but the sides are not (HEB 100) |
| tip at web / at flange ends | channel: the part is longest at this edge |
| tip at heel / at leg end | angle: the heel is the outer corner where the legs meet |
| check left/right in model | this cut has a mirrored counterpart |
| check for mirrored parts | several machined parts on one line: size and position along the member are compared, not left/right |
| cut across corner | the cut is parallel to no side of the profile |
| check section | the section differs from the profile (slotted, halved) or cannot be checked |
| different version | same line but not the same part (mirrored, hole in another place) |

## Limits

- Hidden bodies are counted.
- One run handles about 105 parts, depending on the number of sections. Beyond that it stops with a message and changes nothing.
- Above roughly 50 parts, depending on the number of views, the table comes without item numbers, and the message says so.
- If the model has grown a lot since a run with many numbers, the message asks you to choose **Remove the table** first.

Scripts and agents: always pass `sprache` (`de` or `en`). With `de` the plugin reads the fields without `_en`, with `en` those
ending in `_en`; SolidCraft drops the other set without a message.

Always check the list against the model before you cut.

## Licence

[MIT](LICENSE). The package also contains the licence notices of the libraries it uses.
