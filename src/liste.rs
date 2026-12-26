//! Stückliste Schweißteil: Rohre messen, gleiche zusammenfassen, Tabelle aufs Zeichnungsblatt setzen.
use crate::mass::{self, Art, Mass, Schnitt, Seite, GERADE};
use crate::nummern::{self, Ansicht, Teil};
use crate::sprache::{self, t};
use crate::tf;
use serde_json::{json, Map, Value};

pub const ENTRY: &str = "stueckliste";
/// Jeder SolidCraft-Befehl, den das Plugin aufruft (Manifest `runtime.commands`).
pub const BEFEHLE: &[&str] = &[
    "inspect.measure", "timeline.inspect", "frame.profile.properties", "model.edges", "model.faces",
    "drawing.list", "drawing.open", "drawing.close", "drawing.view.inspect",
    "drawing.symbol.define", "drawing.symbol.place", "drawing.symbol.delete",
    "drawing.note.add", "drawing.note.edit", "drawing.note.delete",
    "storage.get", "storage.set",
];
/// Host-Aufrufe je Lauf ohne Zustimmung des Benutzers.
pub const MAX_AUFRUFE: usize = 256;

/// Die Linien sind ein Zeichnungssymbol, keine Blattskizze: Die geht in der App nur im Arbeitsbereich
/// „Zeichnung“ (gemessen 0.71.0), der Knopf sitzt aber im Modell.
const SYMBOL: &str = "Stückliste Schweißteil";
const SYMBOL_EN: &str = "Weldment cut list";
/// (deutsch, englisch)
const KOPF: [(&str, &str); 8] = [("Pos.", "Item"), ("Stk.", "Qty"), ("Profil", "Profile"), ("Sägelänge", "Cut length"), ("Schnittwinkel", "Cut angles"),
    ("Lage der Schnitte", "Cut orientation"), ("Werkstoff", "Material"), ("kg/Stk.", "kg each")];
/// Spalten, deren Text rechtsbündig steht (Zahlen).
const RECHTS: [bool; 8] = [true, true, false, true, false, false, false, true];
const FUSSNOTE: &str = "Sägelänge von Spitze zu Spitze in mm. Schnittwinkel = Abweichung vom geraden Schnitt.";
const FUSSNOTE_EN: &str = "Cut length from tip to tip in mm. Cut angle = deviation from a square cut.";
/// Auswahl im Dialog: (Wert, deutsch, englisch).
type Wahl = (&'static str, &'static str, &'static str);
/// Schrifthöhen nach ISO 3098.
const SCHRIFTEN: &[Wahl] = &[("1.8", "1,8 mm", "1.8 mm"), ("2.5", "2,5 mm", "2.5 mm"), ("3.5", "3,5 mm", "3.5 mm"), ("5", "5 mm", "5 mm")];
const SCHRIFT: &str = "2.5";
const STANDARD: [&str; 2] = [FUSSNOTE, FUSSNOTE_EN];
const FUSSNOTE_MAX: usize = 200;
/// Abstand Text zu senkrechter Linie, als Teil der Schrifthöhe (1,5 mm bei 2,5 mm Schrift).
const LUFT: f64 = 0.6;
/// Abstand der Tabelle vom Zeichnungsrand.
const RAND: f64 = 5.0;
/// Kein Platz, sondern: nur die alte Tabelle löschen. Von Hand geht das nicht, die Linien (Symbol) lassen
/// sich auf dem Blatt nicht anklicken.
const ENTFERNEN: &str = "entfernen";
const PLAETZE: &[Wahl] = &[
    ("unten_links", "Unten links", "Lower left"),
    ("ueber_schriftfeld", "Unten rechts über dem Schriftfeld", "Lower right, above the title block"),
    ("oben_links", "Oben links", "Upper left"),
    ("oben_rechts", "Oben rechts", "Upper right"),
    ("frei", "Frei (linke obere Ecke angeben)", "Free (enter the upper left corner)"),
    (ENTFERNEN, "Tabelle entfernen", "Remove the table"),
];

/// Positionsnummern an den Rohren.
const NUMMERN: &[Wahl] = &[
    ("auto", "Dort, wo die meisten Rohre in voller Länge liegen", "Where most members show their full length"),
    ("raumbild", "In der isometrischen Ansicht", "In the isometric view"),
    ("aus", "Keine", "No item numbers"),
];

#[derive(Debug, PartialEq)]
pub enum Fehler {
    /// (Feld, Grund)
    Eingabe(String, String),
    /// (Befehl, Grund)
    Befehl(String, String),
}

type Lauf<'a> = &'a mut dyn FnMut(&str, Value) -> Result<Value, Fehler>;

fn eingabe<T>(feld: &str, grund: impl Into<String>) -> Result<T, Fehler> {
    Err(falsch(feld, grund))
}
fn falsch(feld: &str, grund: impl Into<String>) -> Fehler {
    Fehler::Eingabe(feldname(feld, sprache::englisch()), grund.into())
}
fn unerwartet(befehl: &str, was: &str) -> Fehler {
    Fehler::Befehl(befehl.into(), tf!("Antwort ohne {was}", "reply without {was}"))
}

/// Felder, die es im Dialog je Sprache gibt: SolidCraft kennt nur feste Feldtitel, darum hat jede Sprache
/// ihren eigenen Satz, und `sprache` blendet den anderen aus. Die englischen enden auf `_en`.
const FELDER: [&str; 9] = ["zeichnung", "blatt", "platz", "x", "y", "schrift", "fussnote", "fussnote_text", "nummern"];
fn feldname(feld: &str, englisch: bool) -> String {
    if englisch && FELDER.contains(&feld) { format!("{feld}_en") } else { feld.into() }
}

#[derive(Debug, PartialEq)]
pub struct Auftrag {
    /// `sprache::DE` oder `sprache::EN`.
    pub sprache: &'static str,
    /// Name (oder ID) der Zeichnung; leer = die offene bzw. die einzige.
    pub zeichnung: String,
    /// Blattnummer ab 1.
    pub blatt: u64,
    pub platz: String,
    pub x: f64,
    pub y: f64,
    /// Schrifthöhe wie in `SCHRIFTEN`.
    pub schrift: String,
    /// Leer = keine Fußnote.
    pub fussnote: String,
    /// Positionsnummern wie in `NUMMERN`.
    pub nummern: String,
}

pub fn pruefe(p: &Value) -> Result<Auftrag, Fehler> {
    let sprache = match p["sprache"].as_str().unwrap_or(sprache::EN) {
        sprache::DE => sprache::DE,
        sprache::EN => sprache::EN,
        s => return eingabe("sprache", format!("de / en, nicht/not '{s}'")),
    };
    sprache::setze(sprache);
    let p: Map<String, Value> = FELDER.iter().map(|f| (f.to_string(), p[feldname(f, sprache::englisch())].clone())).collect();
    let p = &Value::Object(p);
    let platz = p["platz"].as_str().unwrap_or("unten_links").to_string();
    if !PLAETZE.iter().any(|q| q.0 == platz) {
        return eingabe("platz", tf!("unbekannter Platz '{platz}'", "unknown place '{platz}'"));
    }
    let zahl = |feld: &str| -> Result<f64, Fehler> {
        match &p[feld] {
            Value::Null if platz == "frei" => eingabe(feld, t("fehlt", "missing")),
            Value::Null => Ok(0.0),
            v => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| falsch(feld, t("keine Zahl", "not a number"))),
        }
    };
    let blatt = match &p["blatt"] {
        _ if platz == ENTFERNEN => 1, // gilt für die ganze Zeichnung
        Value::Null => 1,
        v => v.as_u64().filter(|n| *n >= 1).ok_or_else(|| falsch("blatt", t("Blattnummer ab 1 angeben", "enter a sheet number from 1")))?,
    };
    let schrift = p["schrift"].as_str().unwrap_or(SCHRIFT).to_string();
    if !SCHRIFTEN.iter().any(|s| s.0 == schrift) {
        return eingabe("schrift", tf!("unbekannte Schriftgröße '{schrift}'", "unknown text height '{schrift}'"));
    }
    // Leerer Text heißt Standardtext; abgeschaltet wird mit dem Haken.
    let text = p["fussnote_text"].as_str().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(t(FUSSNOTE, FUSSNOTE_EN));
    if text.contains('\n') || text.chars().count() > FUSSNOTE_MAX {
        return eingabe("fussnote_text", tf!("höchstens {FUSSNOTE_MAX} Zeichen in einer Zeile", "at most {FUSSNOTE_MAX} characters on one line"));
    }
    let fussnote = if p["fussnote"] == false { String::new() } else { text.to_string() };
    let nummern = p["nummern"].as_str().unwrap_or("auto").to_string();
    if !NUMMERN.iter().any(|n| n.0 == nummern) {
        return eingabe("nummern", tf!("unbekannte Wahl '{nummern}'", "unknown choice '{nummern}'"));
    }
    Ok(Auftrag { sprache, nummern, schrift, fussnote, zeichnung: p["zeichnung"].as_str().unwrap_or("").trim().to_string(), blatt, x: zahl("x")?, y: zahl("y")?, platz })
}

/// Eine Zeile der Liste.
#[derive(Clone, Debug)]
pub struct Zeile {
    pub stueck: usize,
    pub profil: String,
    pub mass: Option<Mass>,
    pub werkstoff: String,
    pub kg: Option<f64>,
    volumen: f64,
    zusatz: String,
    /// Die Körper dieser Zeile, für die Positionsnummern.
    teile: Vec<Teil>,
}

/// Zahl mit Komma (deutsch) oder Punkt (englisch).
fn de(x: f64, stellen: usize) -> String {
    let z = format!("{x:.stellen$}");
    let z = if z.trim_start_matches(['-', '0', '.']).is_empty() { z.trim_start_matches('-').to_string() } else { z };
    z.replace('.', t(",", "."))
}

/// "Rohr 40x40x2 (3)" und "Rohr 40x40x2 (Holm:2)" (weiteres Exemplar) → "Rohr 40x40x2"
fn ohne_nummer(name: &str) -> &str {
    if let Some(vorn) = nummern::ohne_exemplar(name) {
        return ohne_nummer(vorn);
    }
    let Some((vorn, n)) = name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")) else { return name };
    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) { ohne_nummer(vorn) } else { name }
}

impl Zeile {
    /// Enden nach Winkel sortiert, damit Winkel und Schnittseite in derselben Reihenfolge stehen.
    fn enden(&self) -> Vec<mass::Ende> {
        match &self.mass {
            Some(Mass { schnitt: Schnitt::Gerade { enden, .. }, .. }) => {
                let mut e = enden.to_vec();
                e.sort_by(|a, b| a.winkel.total_cmp(&b.winkel));
                e
            }
            _ => vec![],
        }
    }

    fn lage(&self) -> String {
        let Some(m) = &self.mass else { return t("kein Rahmenprofil – Modell prüfen", "not a frame member – check model").into() };
        let mut l: Vec<String> = Vec::new();
        match &m.schnitt {
            Schnitt::Ausgeklinkt => l.push(t("ausgeklinkt – Länge und Schnitt prüfen", "coped – check length and cuts").into()),
            Schnitt::Gerade { versatz, bearbeitet, .. } => {
                match versatz {
                    None => {}
                    Some(v) if v.abs() < 0.5 => l.push("parallel".into()),
                    Some(v) if v.abs() > 179.5 => l.push(t("gegengleich", "opposed").into()),
                    Some(v) => l.push(tf!("verdreht {}{}°", "rotated {}{}°", if *v > 0.0 { "+" } else { "−" }, de(v.abs(), 0))),
                }
                let mut seiten: Vec<String> = Vec::new();
                for e in self.enden() {
                    let s = match e.seite {
                        Seite::Egal => None,
                        Seite::Breite(b) => Some(tf!("Schräge auf {}er-Seite", "miter across {} mm side", de(b, 0))),
                        Seite::Unklar => Some(t("Schnittseite im Modell prüfen", "check cut side in model").into()),
                        Seite::Eck => Some(t("schräg über Eck", "cut across corner").into()),
                    };
                    for s in s.into_iter().chain(e.spitze.map(|s| t(s.0, s.1).into())) {
                        if !seiten.contains(&s) {
                            seiten.push(s);
                        }
                    }
                }
                l.extend(seiten);
                // Beim Rohr sagt das Vorzeichen von „verdreht“ schon, welches der beiden Teile gemeint ist.
                let vorzeichen = versatz.is_some_and(|v| v.abs() >= 0.5 && v.abs() <= 179.5) && self.enden().iter().all(|e| e.phi.is_none() || e.takt < 360.0);
                if mass::haendig(m) && !vorzeichen {
                    l.push(t("links/rechts im Modell prüfen", "check left/right in model").into());
                }
                if *bearbeitet {
                    l.push(t("mit Bohrung/Bearbeitung", "with holes/machining").into());
                }
            }
        }
        if m.querschnitt_unklar {
            l.push(t("Querschnitt prüfen", "check section").into());
        }
        if !self.zusatz.is_empty() {
            l.push(self.zusatz.clone());
        }
        l.join(", ")
    }

    pub fn zellen(&self, pos: usize) -> [String; 8] {
        let (laenge, winkel) = match &self.mass {
            None => (String::new(), String::new()),
            Some(m) => (
                m.laenge.map(|l| de(l, 1)).unwrap_or_default(),
                match &m.schnitt {
                    Schnitt::Ausgeklinkt => String::new(),
                    Schnitt::Gerade { .. } => self.enden().iter()
                        .map(|e| if e.winkel < GERADE { "0°".to_string() } else { format!("{}°", de(e.winkel, 1)) })
                        .collect::<Vec<_>>().join(" / "),
                },
            ),
        };
        [pos.to_string(), self.stueck.to_string(), self.profil.clone(), laenge, winkel, self.lage(),
         self.werkstoff.clone(), self.kg.map(|k| de(k, 2)).unwrap_or_default()]
    }

    fn gleich(&self, b: &Zeile) -> bool {
        self.profil == b.profil
            && self.werkstoff == b.werkstoff
            && (self.volumen - b.volumen).abs() <= 1e-4 * self.volumen.abs().max(1.0)
            && match (&self.mass, &b.mass) {
                (None, None) => true,
                (Some(x), Some(y)) => mass::gleich(x, y),
                _ => false,
            }
    }
}

/// Rahmenprofil-Feature aus `timeline.inspect`.
struct Profil {
    vorsatz: String,
    name: String,
    koerper: Vec<String>,
    /// Beschreibung für `frame.profile.properties`; Null bei eigenem Querschnitt.
    form: Value,
}

impl Profil {
    fn art(&self) -> Art {
        match self.form["kind"].as_str() {
            Some("angle") => Art::Winkel,
            Some("channel") => Art::U,
            Some("i_beam") => Art::I,
            _ => Art::Andere,
        }
    }
}

fn profile(verlauf: &Value) -> Vec<Profil> {
    let leer = vec![];
    verlauf["features"].as_array().unwrap_or(&leer).iter()
        .filter(|f| f["type"] == "frame_member" && f["suppressed"] != true && f["rolled_back"] != true)
        .map(|f| {
            let d = &f["definition"];
            let mut koerper: Vec<String> = d["names"].as_object().map(|n| n.values().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
            let name = d["body_name"].as_str().unwrap_or("").to_string();
            if koerper.is_empty() {
                koerper.push(name.clone());
            }
            let mut form = d["profile"]["profile"].clone();
            if let Some(o) = form.as_object_mut().filter(|o| o.contains_key("kind")) {
                // Normgröße: SolidCraft liefert Größe und Maße, nimmt aber nur eines von beiden an.
                o.remove("size");
            }
            Profil { vorsatz: format!("F{}:", f["id"]), name, koerper, form }
        })
        .collect()
}

/// Zu welchem Rahmenprofil gehört der Körper? Mehr als die halbe Oberfläche muss von ihm stammen
/// (ein Werkzeugrohr hinterlässt nur einzelne Flächen); sonst zählt der Name aus dem Verlauf.
fn finde_profil(profile: &[Profil], flaechen: &[mass::Flaeche], name: &str) -> Option<usize> {
    let ganz: f64 = flaechen.iter().map(|f| f.inhalt).sum();
    let anteil = |p: &Profil| -> f64 {
        flaechen.iter().filter(|f| f.name.split('|').any(|t| t.starts_with(&p.vorsatz))).map(|f| f.inhalt).sum()
    };
    (0..profile.len()).rev().find(|i| anteil(&profile[*i]) > 0.5 * ganz)
        .or_else(|| (0..profile.len()).rev().find(|i| profile[*i].koerper.iter().any(|n| n == name)))
}

fn zu_viele(was: &str) -> Fehler {
    Fehler::Befehl(ENTRY.into(), tf!("Zu groß für einen Lauf ({was}): SolidCraft erlaubt einem Plugin nur {MAX_AUFRUFE} Befehle je Lauf. Es wurde nichts geändert.",
        "Too large for one run ({was}): SolidCraft allows a plugin only {MAX_AUFRUFE} commands per run. Nothing was changed."))
}

/// Misst alle Körper der Konstruktion und fasst gleiche zusammen.
pub fn erfasse(run: Lauf) -> Result<Vec<Zeile>, Fehler> {
    let gemessen = run("inspect.measure", json!({}))?;
    let koerper = gemessen["bodies"].as_array().ok_or_else(|| unerwartet("inspect.measure", "bodies"))?;
    if koerper.is_empty() {
        return Err(Fehler::Befehl(ENTRY.into(), t("Die Konstruktion enthält keinen Körper.", "The design has no bodies.").into()));
    }
    let namen: Vec<&str> = koerper.iter().map(|b| b["name"].as_str().unwrap_or("")).collect();
    if let Some(n) = namen.iter().enumerate().find(|(i, n)| namen[..*i].contains(n)).map(|x| x.1) {
        return Err(Fehler::Befehl(ENTRY.into(), tf!("Zwei Körper heißen gleich ('{n}'). Bitte einen umbenennen.", "Two bodies have the same name ('{n}'). Please rename one.")));
    }
    let profile = profile(&run("timeline.inspect", json!({"features": "all"}))?);
    let mut formen: Vec<(&Value, Option<Option<f64>>)> = Vec::new();
    for p in &profile {
        if p.form.is_object() && !formen.iter().any(|(f, _)| *f == &p.form) {
            formen.push((&p.form, None));
        }
    }
    // Je Körper zwei Aufrufe, je Querschnitt einer; für Tabelle, Ersetzen und Lesen braucht es 37.
    if 2 * koerper.len() + formen.len() + 37 > MAX_AUFRUFE {
        return Err(zu_viele(&tf!("{} Körper, {} Querschnitte", "{} bodies, {} sections", koerper.len(), formen.len())));
    }
    let mut zeilen: Vec<Zeile> = Vec::new();
    for (b, name) in koerper.iter().zip(&namen) {
        let k = run("model.edges", json!({"body": name}))?;
        let f = run("model.faces", json!({"body": name}))?;
        let kanten = mass::kanten(&k).ok_or_else(|| unerwartet("model.edges", t("lesbare Kanten", "readable edges")))?;
        let flaechen = mass::flaechen(&f).ok_or_else(|| unerwartet("model.faces", t("lesbare Flächen", "readable faces")))?;
        let profil = finde_profil(&profile, &flaechen, name);
        let stoff = b["material"].as_str().unwrap_or("");
        let zugewiesen = !stoff.is_empty() && stoff != "Default";
        let mut achse = None;
        let mass = match profil {
            Some(i) => {
                let p = &profile[i];
                // Sollfläche rechnet SolidCraft selbst, auch mit Parametern in den Maßen. Kennt es den
                // Querschnitt nicht, bleibt sie leer, und die Zeile bekommt „Querschnitt prüfen“.
                let soll = match formen.iter_mut().find(|(f, _)| *f == &p.form) {
                    Some((f, merk)) => *merk.get_or_insert_with(|| run("frame.profile.properties", json!({"profile": f})).ok().and_then(|r| r["area"].as_f64())),
                    None => None,
                };
                achse = mass::achse(&kanten, &flaechen, soll);
                Some(mass::messe(&kanten, &flaechen, soll, p.art())
                    .ok_or_else(|| Fehler::Befehl(ENTRY.into(), tf!("Körper '{name}' lässt sich nicht messen.", "Body '{name}' cannot be measured.")))?)
            }
            None => None,
        };
        let neu = Zeile {
            stueck: 1,
            profil: profil.map(|i| profile[i].name.as_str()).filter(|n| !n.is_empty()).unwrap_or_else(|| ohne_nummer(name)).to_string(),
            mass,
            werkstoff: if zugewiesen { stoff.to_string() } else { String::new() },
            kg: if zugewiesen { b["mass_g"].as_f64().map(|g| g / 1000.0) } else { None },
            volumen: b["volume_mm3"].as_f64().unwrap_or(0.0),
            zusatz: String::new(),
            teile: Teil::neu(name, &kanten, achse).into_iter().collect(),
        };
        match zeilen.iter_mut().find(|z| z.gleich(&neu)) {
            Some(z) => {
                z.stueck += 1;
                z.teile.extend(neu.teile);
            }
            None => zeilen.push(neu),
        }
    }
    let rang = |z: &Zeile| z.mass.is_none();
    let laenge = |z: &Zeile| z.mass.as_ref().and_then(|m| m.laenge).unwrap_or(0.0);
    zeilen.sort_by(|a, b| rang(a).cmp(&rang(b)).then_with(|| a.profil.cmp(&b.profil)).then_with(|| laenge(b).total_cmp(&laenge(a))));
    // Zwei Zeilen mit gleichem Text sind verschiedene Teile (z. B. Spiegelteile): nicht stillschweigend.
    let texte: Vec<_> = zeilen.iter().map(|z| z.zellen(0)[2..].to_vec()).collect();
    for i in 0..zeilen.len() {
        if zeilen[i].mass.is_some() && texte.iter().enumerate().any(|(j, t)| j != i && *t == texte[i]) {
            zeilen[i].zusatz = t("andere Ausführung – Modell prüfen", "different version – check model").into();
        }
    }
    // Von bearbeiteten Teilen sind nur Größe und Lage der Flächen längs verglichen, nicht links und rechts.
    for z in &mut zeilen {
        let bearbeitet = z.mass.as_ref().is_some_and(|m| m.querschnitt_unklar || !matches!(m.schnitt, Schnitt::Gerade { bearbeitet: false, .. }));
        if z.stueck > 1 && bearbeitet {
            z.zusatz = [z.zusatz.as_str(), t("auf Spiegelteile prüfen", "check for mirrored parts")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", ");
        }
    }
    Ok(zeilen)
}

fn zitat(name: &str) -> String {
    tf!("„{name}“", "“{name}”")
}

/// Zeichnung (ID, Name) zur Eingabe; leer = die offene, sonst die einzige.
fn finde_zeichnung(a: &Auftrag, liste: &Value) -> Result<(String, String), Fehler> {
    let leer = vec![];
    let z = liste["drawings"].as_array().unwrap_or(&leer);
    if z.is_empty() {
        return eingabe("zeichnung", t("Es gibt noch keine Zeichnung. Zuerst eine Zeichnung mit einem Blatt anlegen.", "There is no drawing yet. Create a drawing with a sheet first."));
    }
    let alle = || z.iter().filter_map(|d| d["name"].as_str()).map(zitat).collect::<Vec<_>>().join(", ");
    let treffer: Vec<&Value> = if a.zeichnung.is_empty() {
        let offen: Vec<&Value> = z.iter().filter(|d| d["open"] == true).collect();
        if offen.is_empty() { z.iter().collect() } else { offen }
    } else {
        z.iter().filter(|d| d["id"] == a.zeichnung.as_str() || d["name"] == a.zeichnung.as_str()).collect()
    };
    let d = match treffer[..] {
        [d] => d,
        [] => return eingabe("zeichnung", tf!("Zeichnung „{}“ gibt es nicht. Vorhanden: {}", "There is no drawing “{}”. Available: {}", a.zeichnung, alle())),
        _ => return eingabe("zeichnung", tf!("Mehrere Zeichnungen passen, bitte den Namen angeben: {}", "Several drawings match, please enter the name: {}", alle())),
    };
    let blaetter = d["sheets"].as_u64().unwrap_or(0);
    if a.blatt > blaetter {
        return eingabe("blatt", tf!("Blatt {} gibt es nicht, die Zeichnung hat {blaetter}.", "There is no sheet {}, the drawing has {blaetter}.", a.blatt));
    }
    let text = |f: &str| d[f].as_str().unwrap_or("").to_string();
    Ok((text("id"), text("name")))
}

/// Umschließendes Rechteck eines Textes: (links, unten, rechts, oben).
fn textkasten(notiz: &Value) -> Option<[f64; 4]> {
    let ecken = notiz["layout"]["text_box"].as_array()?;
    let mut k = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for e in ecken {
        let (x, y) = (e[0].as_f64()?, e[1].as_f64()?);
        k = [k[0].min(x), k[1].min(y), k[2].max(x), k[3].max(y)];
    }
    (!ecken.is_empty()).then_some(k)
}

/// Entfernt die Tabelle des letzten Laufs; von Hand Gelöschtes ist schon weg und wird übergangen.
fn entferne_alte(alt: &Value, notizen: &[String], offen: &Value, run: Lauf) -> Result<(), Fehler> {
    let leer = vec![];
    for n in alt["notizen"].as_array().unwrap_or(&leer).iter().filter_map(|n| n.as_str()) {
        if notizen.iter().any(|x| x == n) {
            run("drawing.note.delete", json!({"note": n}))?;
        }
    }
    let da = offen["symbols"].as_array().unwrap_or(&leer);
    if alt["symbol"].is_string() && da.iter().any(|s| s["id"] == alt["symbol"]) {
        run("drawing.symbol.delete", json!({"symbol": alt["symbol"], "placements": "delete"}))?;
    }
    Ok(())
}

/// Freier Symbolname: Hat schon jemand ein Symbol so genannt, wird nummeriert.
fn symbolname(offen: &Value, eigenes: &Value) -> String {
    let leer = vec![];
    let da = offen["symbols"].as_array().unwrap_or(&leer);
    let frei = |n: &String| !da.iter().any(|s| s["name"] == **n && s["id"] != *eigenes);
    let name = t(SYMBOL, SYMBOL_EN);
    std::iter::once(name.to_string()).chain((2..).map(|i| format!("{name} ({i})"))).find(frei).unwrap_or_default()
}

/// Linke obere Ecke der Tabelle (b × h samt Fußnote) auf dem Blatt.
fn ecke(a: &Auftrag, blatt: &Value, b: f64, h: f64) -> Result<(f64, f64), Fehler> {
    let z = |v: &Value| v.as_f64().unwrap_or(0.0);
    let (bb, bh) = (z(&blatt["size_mm"][0]), z(&blatt["size_mm"][1]));
    if bb <= 0.0 || bh <= 0.0 {
        return Err(unerwartet("drawing.open", t("Blattgröße", "sheet size")));
    }
    let r = &blatt["margins"];
    let (links, rechts) = (z(&r["left_mm"]) + RAND, bb - z(&r["right_mm"]) - RAND);
    let (unten, oben) = (z(&r["bottom_mm"]) + RAND, bh - z(&r["top_mm"]) - RAND);
    let (feld_b, feld) = (z(&blatt["title_block"]["size_mm"][0]), z(&blatt["title_block"]["size_mm"][1]));
    let (x, y) = match a.platz.as_str() {
        "oben_links" => (links, oben),
        "oben_rechts" => (rechts - b, oben),
        "ueber_schriftfeld" => (rechts - b, unten + feld + h),
        "frei" => (a.x, a.y),
        _ => (links, unten + h),
    };
    if x < 0.0 || x + b > bb || y > bh || y - h < 0.0 {
        return eingabe("platz", tf!(
            "Die Tabelle ({} × {} mm) passt dort nicht aufs Blatt ({} × {} mm).", "The table ({} × {} mm) does not fit on the sheet there ({} × {} mm).", de(b, 0), de(h, 0), de(bb, 0), de(bh, 0)));
    }
    // Das Schriftfeld sitzt in der rechten unteren Ecke des Rahmens.
    if !["ueber_schriftfeld", "frei"].contains(&a.platz.as_str()) && feld_b > 0.0 && x + b > rechts + RAND - feld_b && y - h < unten - RAND + feld {
        return eingabe("platz", tf!(
            "Die Tabelle ({} × {} mm) würde dort ins Schriftfeld ragen. Kleinere Schrift oder einen anderen Platz wählen.",
            "The table ({} × {} mm) would overlap the title block there. Choose smaller text or another place.", de(b, 0), de(h, 0)));
    }
    Ok((x, y))
}

/// Löscht die Tabelle der Zeichnung, egal auf welchem Blatt sie liegt.
fn entferne(a: &Auftrag, run: Lauf) -> Result<Value, Fehler> {
    let liste = run("drawing.list", json!({}))?;
    let (zeichnung, name) = finde_zeichnung(a, &liste)?;
    let leer = vec![];
    let vorher = liste["drawings"].as_array().unwrap_or(&leer).iter().find(|d| d["open"] == true).map(|d| d["id"].clone());
    let mut daten = run("storage.get", json!({}))?["document"].as_object().cloned().unwrap_or_default();
    let Some(alt) = daten.get_mut("tabellen").and_then(|t| t.as_object_mut()).and_then(|t| t.remove(&zeichnung)) else {
        return eingabe("platz", tf!("In der Zeichnung „{name}“ steht keine Stückliste.", "The drawing “{name}” has no cut list."));
    };
    let offen = run("drawing.open", json!({"drawing": zeichnung}))?;
    let notizen = notizen_ids(&offen);
    entferne_alte(&alt, &notizen, &offen, run)?;
    run("storage.set", json!({"document": daten}))?;
    ansicht_zurueck(vorher, &zeichnung, run)?;
    Ok(json!({"meldung": t("Tabelle entfernt.", "Table removed."), "zeichnung": name}))
}

fn notizen_ids(offen: &Value) -> Vec<String> {
    let leer = vec![];
    let blaetter = offen["sheets"].as_array().unwrap_or(&leer);
    // Notizen an einer Ansicht (Positionsnummern) stehen bei der Ansicht, nicht beim Blatt (gemessen 0.71.0).
    let ansichten = blaetter.iter().flat_map(|b| b["views"].as_array().unwrap_or(&leer));
    blaetter.iter().chain(ansichten).flat_map(|b| b["notes"].as_array().unwrap_or(&leer))
        .filter_map(|n| n.as_str().map(String::from)).collect()
}

/// Ansicht so verlassen, wie sie war.
fn ansicht_zurueck(vorher: Option<Value>, zeichnung: &str, run: Lauf) -> Result<(), Fehler> {
    match vorher {
        None => { run("drawing.close", json!({}))?; }
        Some(v) if v != zeichnung => { run("drawing.open", json!({"drawing": v}))?; }
        _ => {}
    }
    Ok(())
}

/// Ansichten, die für die Positionsnummern in Frage kommen. Err(Hinweis), wenn es keine gibt; das Raumbild ist
/// im Dialog ausdrücklich gewählt, darum bricht sein Fehlen ab, bevor etwas geändert ist.
fn waehle_ansichten(a: &Auftrag, ansichten: Vec<Ansicht>) -> Result<Result<Vec<Ansicht>, String>, Fehler> {
    if a.nummern == "raumbild" {
        let r: Vec<Ansicht> = ansichten.into_iter().filter(|v| v.raumbild()).collect();
        return if r.is_empty() { eingabe("nummern", tf!("Auf Blatt {} gibt es keine isometrische Ansicht.", "Sheet {} has no isometric view.", a.blatt)) } else { Ok(Ok(r)) };
    }
    Ok(if ansichten.is_empty() { Err(t("keine Positionsnummern: Auf dem Blatt ist keine passende Ansicht", "no item numbers: the sheet has no suitable view").into()) } else { Ok(ansichten) })
}

pub fn baue(a: &Auftrag, run: Lauf) -> Result<Value, Fehler> {
    sprache::setze(a.sprache);
    if a.platz == ENTFERNEN {
        return entferne(a, run);
    }
    let gezaehlt = std::cell::Cell::new(0usize);
    let run: Lauf = &mut |b, v| {
        gezaehlt.set(gezaehlt.get() + 1);
        run(b, v)
    };
    let liste = run("drawing.list", json!({}))?;
    let (zeichnung, zeichnung_name) = finde_zeichnung(a, &liste)?;
    let leer = vec![];
    let vorher = liste["drawings"].as_array().unwrap_or(&leer).iter().find(|d| d["open"] == true).map(|d| d["id"].clone());
    let zeilen = erfasse(run)?;

    let gespeichert = run("storage.get", json!({}))?;
    let mut daten = gespeichert["document"].as_object().cloned().unwrap_or_default();
    let mut tabellen: Map<String, Value> = daten.get("tabellen").and_then(|t| t.as_object()).cloned().unwrap_or_default();

    let offen = run("drawing.open", json!({"drawing": zeichnung}))?;
    let blaetter = offen["sheets"].as_array().ok_or_else(|| unerwartet("drawing.open", "sheets"))?;
    let blatt = blaetter.get(a.blatt as usize - 1).ok_or_else(|| unerwartet("drawing.open", t("das gewählte Blatt", "the chosen sheet")))?;
    let blatt_id = blatt["id"].as_str().ok_or_else(|| unerwartet("drawing.open", t("Blatt-ID", "sheet id")))?;
    let notizen = notizen_ids(&offen);
    let alt = tabellen.get(&zeichnung).cloned().unwrap_or(Value::Null);
    // Noch nötig: alte Tabelle weg (Texte samt Nummern, Symbol), 9 Texte setzen und rücken, Symbol anlegen
    // und setzen, Speichern, Ansicht.
    let texte = KOPF.len() + 1;
    let alte = alt["notizen"].as_array().map_or(0, |n| n.len());
    let teile: Vec<(usize, &Teil)> = zeilen.iter().enumerate().flat_map(|(i, z)| z.teile.iter().map(move |t| (i + 1, t))).collect();
    if gezaehlt.get() + alte.max(texte) + 2 * texte + 5 > MAX_AUFRUFE {
        return Err(zu_viele(if alte > texte {
            t("samt alter Positionsnummern; zuerst „Tabelle entfernen“", "including old item numbers; first choose “Remove the table”")
        } else {
            t("Tabelle", "table")
        }));
    }
    let views = blatt["views"].as_array().unwrap_or(&leer);
    // Je Nummer ein Aufruf jetzt und einer beim nächsten Ersetzen; sonst ginge der erste Lauf, der zweite nicht.
    let passt = gezaehlt.get() + views.len() + alte.max(texte + teile.len()) + 2 * texte + 5 + teile.len() <= MAX_AUFRUFE;
    let mut ansichten = Vec::new();
    let mut raender = Vec::new();
    let nummern_in = if a.nummern == "aus" {
        None
    } else if !passt {
        Some(Err(tf!("keine Positionsnummern: zu viele Teile ({}) für einen Lauf", "no item numbers: too many parts ({}) for one run", teile.len())))
    } else {
        for v in views {
            let Some(id) = v["id"].as_str() else { continue };
            let i = run("drawing.view.inspect", json!({"view": id}))?;
            raender.push((id.to_string(), nummern::rand(&i)));
            ansichten.extend(Ansicht::lies(&i, v["label"].as_str().unwrap_or("")));
        }
        Some(waehle_ansichten(a, ansichten)?)
    };
    entferne_alte(&alt, &notizen, &offen, run)?;

    // Je Spalte eine mehrzeilige Notiz; SolidCraft nennt die echte Textbreite und den Zeilenabstand.
    let zellen: Vec<[String; 8]> = zeilen.iter().enumerate().map(|(i, z)| z.zellen(i + 1)).collect();
    let n = zellen.len() + 1;
    let mut ids = Vec::new();
    let mut breiten = Vec::new();
    let mut hoehe: f64 = 0.0;
    let schrift: f64 = a.schrift.parse().map_err(|_| falsch("schrift", t("keine Zahl", "not a number")))?;
    let luft = LUFT * schrift;
    let mut notiz = |run: Lauf, text: &str| -> Result<[f64; 4], Fehler> {
        let r = run("drawing.note.add", json!({"anchor": {"sheet": blatt_id}, "at": [20.0, 20.0], "content": text, "cap_mm": schrift}))?;
        ids.push(r["note"].as_str().ok_or_else(|| unerwartet("drawing.note.add", "note"))?.to_string());
        textkasten(&r).ok_or_else(|| unerwartet("drawing.note.add", "text_box"))
    };
    for s in 0..KOPF.len() {
        // Leere Zelle = geschütztes Leerzeichen, damit jede Spalte gleich viele Zeilen behält.
        let text: Vec<&str> = std::iter::once(t(KOPF[s].0, KOPF[s].1)).chain(zellen.iter().map(|z| if z[s].is_empty() { "\u{a0}" } else { z[s].as_str() })).collect();
        let k = notiz(run, &text.join("\n"))?;
        breiten.push(k[2] - k[0] + 2.0 * luft);
        if s > 0 && (k[3] - k[1] - hoehe).abs() > 0.01 {
            return Err(Fehler::Befehl("drawing.note.add".into(), t("Spalten haben verschieden hohe Texte, Tabelle abgebrochen", "columns came out with different heights, table cancelled").into()));
        }
        hoehe = k[3] - k[1];
    }
    let fuss = if a.fussnote.is_empty() { None } else { Some(notiz(run, &a.fussnote)?) };
    let zeile = (hoehe - schrift) / (n - 1) as f64;
    let tab_hoehe = zeile * n as f64;
    let breite: f64 = breiten.iter().sum();
    let (x0, y0) = ecke(a, blatt, breite.max(fuss.map_or(0.0, |f| f[2] - f[0])), tab_hoehe + if fuss.is_some() { zeile } else { 0.0 })?;

    let mut xs = vec![x0];
    for b in &breiten {
        xs.push(xs[xs.len() - 1] + b);
    }
    let mitte = y0 - tab_hoehe / 2.0;
    for s in 0..KOPF.len() {
        let (x, richtung) = if RECHTS[s] { (xs[s + 1] - luft, "right") } else { (xs[s] + luft, "left") };
        run("drawing.note.edit", json!({"note": ids[s], "set": {"at": [x, mitte], "align": richtung}}))?;
    }
    if fuss.is_some() {
        run("drawing.note.edit", json!({"note": ids[KOPF.len()], "set": {"at": [x0, y0 - tab_hoehe - zeile / 2.0]}}))?;
    }

    // Linien vom Einfügepunkt (linke obere Ecke) aus.
    let (xe, ye) = (xs[xs.len() - 1] - x0, -tab_hoehe);
    let waagrecht = (0..=n).map(|i| -zeile * i as f64).map(|y| [[0.0, y], [xe, y]]);
    let senkrecht = xs.iter().map(|x| [[x - x0, 0.0], [x - x0, ye]]);
    let striche: Vec<Value> = waagrecht.chain(senkrecht)
        .map(|[a, b]| json!({"stroke": {"path": [{"type": "line", "a": a, "b": b}], "line": "thin"}})).collect();
    let symbol = run("drawing.symbol.define", json!({"name": symbolname(&offen, &alt["symbol"]), "pieces": striche}))?["symbol"].clone();
    if !symbol.is_string() {
        return Err(unerwartet("drawing.symbol.define", "symbol"));
    }
    run("drawing.symbol.place", json!({"symbol": symbol, "anchor": {"sheet": blatt_id}, "at": [x0, y0]}))?;

    let mut hinweis = String::new();
    match nummern_in {
        None => {}
        Some(Err(h)) => hinweis = tf!(" Hinweis: {h}.", " Note: {h}."),
        Some(Ok(ansichten)) => {
            let z = |v: &Value| v.as_f64().unwrap_or(0.0);
            let (bb, bh, r, f) = (z(&blatt["size_mm"][0]), z(&blatt["size_mm"][1]), &blatt["margins"], &blatt["title_block"]["size_mm"]);
            let feld = [z(&r["left_mm"]), z(&r["bottom_mm"]), bb - z(&r["right_mm"]), bh - z(&r["top_mm"])];
            let mut sperren = vec![[x0, y0 - tab_hoehe - zeile, x0 + breite.max(fuss.map_or(0.0, |f| f[2] - f[0])), y0], [feld[2] - z(&f[0]), feld[1], feld[2], feld[1] + z(&f[1])]];
            let hoehe = nummern::KREIS * schrift;
            let mut gesetzt = 0;
            let mut offen = vec![true; teile.len()];
            let mut benutzt = Vec::new();
            // Was in der besten Ansicht verdeckt ist, bekommt seine Nummer in der nächsten.
            while let Some(ansicht) = nummern::beste(&ansichten, &teile, &offen) {
                let belegt: Vec<[f64; 4]> = raender.iter().filter(|r| r.0 != ansicht.id).filter_map(|r| r.1).chain(sperren.iter().copied()).collect();
                let neue = nummern::setze(ansicht, &teile, &offen, hoehe, feld, &belegt);
                if neue.is_empty() {
                    break;
                }
                for n in neue {
                    offen[n.teil] = false;
                    let r = run("drawing.note.add", json!({
                        "anchor": {"edge": {"view": ansicht.id, "edge": {"body": n.koerper, "index": n.kante, "path": n.pfad}}},
                        "at": n.at, "content": nummern::zeichen(n.pos), "cap_mm": hoehe, "align": if n.rechts { "left" } else { "right" }}));
                    // Weist SolidCraft eine Kante ab, fehlt diese eine Nummer, und die Meldung sagt es.
                    if let Some(id) = r.ok().and_then(|r| r["note"].as_str().map(String::from)) {
                        ids.push(id);
                        gesetzt += 1;
                        let h = 0.7 * hoehe;
                        sperren.push([n.kreis[0] - h, n.kreis[1] - h, n.kreis[0] + h, n.kreis[1] + h]);
                    }
                }
                benutzt.push(zitat(&ansicht.name));
            }
            hinweis = tf!(" {gesetzt} Positionsnummern in Ansicht {}.", " {gesetzt} item numbers in view {}.", benutzt.join(", "));
            let ganz: usize = zeilen.iter().map(|z| z.stueck).sum();
            if gesetzt < ganz {
                hinweis += &tf!(" Hinweis: {} Teile ohne Nummer (dort verdeckt oder nicht gezeichnet).", " Note: parts without a number: {} (hidden or not drawn there).", ganz - gesetzt);
            }
        }
    }

    let ersetzt = !alt.is_null();
    tabellen.insert(zeichnung.clone(), json!({"symbol": symbol, "notizen": ids}));
    daten.insert("tabellen".into(), Value::Object(tabellen));
    daten.insert("zuletzt".into(), json!({"sprache": a.sprache, "zeichnung": zeichnung_name, "blatt": a.blatt, "platz": a.platz, "x": a.x, "y": a.y,
        "schrift": a.schrift, "nummern": a.nummern, "fussnote": !a.fussnote.is_empty(),
        // Nur ein eigener Text wird gemerkt, der Standardtext richtet sich nach der Sprache.
        "fussnote_text": Some(&a.fussnote).filter(|f| !f.is_empty() && !STANDARD.contains(&f.as_str()))}));
    run("storage.set", json!({"document": daten}))?;

    ansicht_zurueck(vorher, &zeichnung, run)?;
    Ok(json!({
        "meldung": tf!("Tabelle mit {} Positionen, {} Teile, {}.{hinweis}", "Table with {} items, {} parts, {}.{hinweis}", zeilen.len(), zeilen.iter().map(|z| z.stueck).sum::<usize>(),
            if ersetzt { t("alte Tabelle ersetzt", "old table replaced") } else { t("neu angelegt", "newly created") }),
        "zeichnung": zeichnung_name, "blatt": blatt["name"], "ecke_mm": [x0, y0], "groesse_mm": [breite, tab_hoehe], "kopf": KOPF.map(|k| t(k.0, k.1)), "zeilen": zellen,
    }))
}

/// Dialog-Hook: letzte Einstellungen vorschlagen. Rein lesend – `drawing.*` ist hier nicht erlaubt
/// (gemessen 0.71.0: „edit command drawing.list from read entry“), darum keine Blattliste.
/// `gemerkt`: Sprache des letzten Laufs in irgendeiner Konstruktion.
pub fn dialog(run: Lauf, gemerkt: Option<&str>) -> Result<Value, Fehler> {
    let gespeichert = run("storage.get", json!({}))?;
    let zuletzt = &gespeichert["document"]["zuletzt"];
    let mut antwort = json!({});
    if !PLAETZE.iter().any(|p| zuletzt["platz"] == p.0) {
        if let Some(s) = gemerkt.filter(|s| [sprache::DE, sprache::EN].contains(s)) {
            antwort["sprache"] = json!({"default": s});
        }
        return Ok(antwort);
    }
    // Konstruktionen aus der Zeit vor der Sprachwahl waren immer deutsch.
    antwort["sprache"] = json!({"default": if zuletzt["sprache"] == sprache::EN { sprache::EN } else { sprache::DE }});
    for f in FELDER {
        let frei = zuletzt["platz"] == "frei";
        let standard = f == "fussnote_text" && STANDARD.iter().any(|s| zuletzt[f] == *s);
        if !zuletzt[f].is_null() && !standard && (frei || !["x", "y"].contains(&f)) {
            for en in [false, true] {
                antwort[feldname(f, en)] = json!({"default": zuletzt[f]});
            }
        }
    }
    Ok(antwort)
}

/// Feldsatz einer Sprache. Texte, die SolidCraft selbst im Wörterbuch hat („Drawing“, „None“, „Top left“), übersetzt es
/// in die Sprache der Oberfläche; sie dürfen hier nicht allein stehen, sonst mischt der Dialog zwei Sprachen.
fn felder(en: bool) -> Vec<(String, Value)> {
    let w = |de: &'static str, eng: &'static str| if en { eng } else { de };
    let wahl = |l: &[Wahl]| l.iter().map(|q| json!({"const": q.0, "title": if en { q.2 } else { q.1 }})).collect::<Vec<_>>();
    let hier = json!({"field": "sprache", "eq": w(sprache::DE, sprache::EN)});
    // Ein ausgeblendetes Feld trifft keine Bedingung: Was an `platz` oder `fussnote` hängt, folgt der Sprache von selbst.
    let frei = json!({"field": feldname("platz", en), "eq": "frei"});
    let mit_fussnote = json!({"field": feldname("fussnote", en), "eq": true});
    let f = [
        json!({"type": "string", "title": w("Zeichnung", "Drawing name"), "default": "", "x-solidcraft-visible-when": hier,
            "description": w("Name der Zeichnung. Leer lassen, wenn es nur eine gibt.", "Name of the drawing. Leave empty if there is only one.")}),
        json!({"type": "integer", "title": w("Blatt Nr.", "Sheet no."), "default": 1, "minimum": 1, "x-solidcraft-visible-when": hier,
            "description": w("Auf dieses Blatt der Zeichnung kommt die Tabelle", "The table goes on this sheet of the drawing")}),
        json!({"type": "string", "title": w("Platz auf dem Blatt", "Place on the sheet"), "oneOf": wahl(PLAETZE), "default": "unten_links", "x-solidcraft-visible-when": hier}),
        json!({"type": "number", "title": w("Abstand vom linken Blattrand (mm)", "Distance from the left sheet edge (mm)"), "default": 15, "minimum": 0, "x-solidcraft-visible-when": frei}),
        json!({"type": "number", "title": w("Höhe der Oberkante über dem unteren Blattrand (mm)", "Height of the top edge above the lower sheet edge (mm)"), "default": 60, "minimum": 0, "x-solidcraft-visible-when": frei}),
        json!({"type": "string", "title": w("Schriftgröße", "Text height"), "oneOf": wahl(SCHRIFTEN), "default": SCHRIFT, "x-solidcraft-visible-when": hier}),
        json!({"type": "boolean", "title": w("Fußnote unter der Tabelle", "Footnote below the table"), "default": true, "x-solidcraft-visible-when": hier}),
        json!({"type": "string", "title": w("Text der Fußnote", "Footnote text"), "default": w(FUSSNOTE, FUSSNOTE_EN), "x-solidcraft-visible-when": mit_fussnote}),
        json!({"type": "string", "title": w("Positionsnummern an den Rohren", "Item numbers on the members"), "oneOf": wahl(NUMMERN), "default": "auto", "x-solidcraft-visible-when": hier}),
    ];
    FELDER.iter().map(|n| feldname(n, en)).zip(f).collect()
}

fn schema() -> Value {
    let mut p = Map::new();
    p.insert("sprache".into(), json!({"type": "string", "title": "Sprache / Language", "default": sprache::EN,
        "description": "Scripts: always set this. de reads the fields without _en, en those ending in _en; SolidCraft drops the others without a message.",
        "oneOf": [{"const": sprache::DE, "title": "Deutsch"}, {"const": sprache::EN, "title": "English"}]}));
    p.extend(felder(false));
    p.extend(felder(true));
    json!({
        "type": "object",
        "title": "Stückliste Schweißteil / Weldment Cut List",
        "description": "Misst alle Profile und setzt eine Tabelle mit Sägelängen und Schnittwinkeln auf das Zeichnungsblatt. Nach Änderungen am Modell erneut ausführen, die alte Tabelle wird ersetzt. / Measures all members and puts a table of cut lengths and angles on the drawing sheet. Run it again after changing the model; the old table is replaced.",
        "additionalProperties": false,
        "x-solidcraft-field-order": "declared",
        "x-solidcraft-icon": "icons/stueckliste.svg",
        // Im 3D-Fenster gibt es nichts zu zeigen, die Tabelle steht nur auf dem Blatt.
        "x-solidcraft-preview": false,
        "properties": p,
        "required": ["platz", "platz_en"],
    })
}

pub fn manifest(version: &str) -> Value {
    json!({
        "id": "schweissliste",
        "name": "Stückliste Schweißteil / Weldment Cut List",
        "version": version,
        "description": "Cut list for weldments: cut lengths, cut angles and item numbers on the drawing sheet. / Sägeliste für Schweißteile: Sägelängen, Schnittwinkel und Positionsnummern auf dem Zeichnungsblatt.",
        "min_host_version": "0.71.0",
        // SolidCraft bietet neue Releases dieses Repos auf der Plugin-Karte an.
        "updates": {"github": "RSalli71/solidcraft-schweissliste"},
        "capabilities": ["commands@0.2", "dialog@0.1", "storage@0.1", "user-storage@0.1"],
        "runtime": {
            "module": "schweissliste.wasm",
            "entries": [{
                "name": ENTRY,
                "effect": "edit",
                "model_group": false,
                "dialog_hook": true,
                "input_schema": schema(),
                "slots": [{"kind": "ribbon", "name": "Weldments", "label": "Stückliste / Cut List"}],
            }],
            "commands": BEFEHLE,
            "data_format": 1,
            "limits": {"fuel": 5_000_000_000u64, "deadline_ms": 30000, "memory_mib": 64, "host_calls": MAX_AUFRUFE},
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mass::attrappe::{prisma, rechteck};
    use crate::nummern::tests::ansicht;
    use std::collections::BTreeMap;

    /// Nachgebautes SolidCraft: eine Zeichnung mit zwei Blättern, Körper nach Vorgabe.
    struct Attrappe {
        koerper: Vec<(String, (Value, Value), f64, &'static str)>,
        profil: Vec<String>,
        notizen: BTreeMap<String, Value>,
        /// Symbol → (Name, Striche, Blätter, auf denen es sitzt)
        symbole: BTreeMap<String, (String, usize, Vec<String>)>,
        offen: Option<String>,
        speicher: Value,
        zaehler: usize,
        aufrufe: Vec<String>,
        hoch: bool,
        schriften: Vec<f64>,
        ansichten: Vec<Value>,
        /// Körper, deren Kante SolidCraft abweist.
        stur: &'static str,
    }

    impl Attrappe {
        fn neu(teile: &[(&str, (Value, Value), &'static str)]) -> Self {
            Attrappe {
                koerper: teile.iter().map(|t| (t.0.to_string(), t.1.clone(), 1000.0, t.2)).collect(),
                profil: teile.iter().filter(|t| t.0.starts_with("Rohr")).map(|t| t.0.to_string()).collect(),
                notizen: BTreeMap::new(), symbole: BTreeMap::new(), offen: None, speicher: Value::Null,
                zaehler: 0, aufrufe: vec![], hoch: false, schriften: vec![], ansichten: vec![], stur: "",
            }
        }
        fn id(&mut self, v: &str) -> String {
            self.zaehler += 1;
            format!("{v}{}", self.zaehler)
        }
        fn ruf(&mut self, b: &str, p: Value) -> Result<Value, Fehler> {
            assert!(BEFEHLE.contains(&b), "{b} fehlt im Manifest");
            self.aufrufe.push(b.into());
            let text = |f: &str| p[f].as_str().unwrap_or("").to_string();
            Ok(match b {
                "drawing.list" => json!({"drawings": [{"id": "z1", "name": "Rahmen", "sheets": 2, "open": self.offen.as_deref() == Some("z1")},
                                                      {"id": "z2", "name": "Andere", "sheets": 1, "open": self.offen.as_deref() == Some("z2")}]}),
                "inspect.measure" => json!({"bodies": self.koerper.iter().map(|k| json!({"name": k.0, "material": k.3, "mass_g": 1234.0, "volume_mm3": k.2})).collect::<Vec<_>>()}),
                "timeline.inspect" => {
                    let n: Map<String, Value> = self.profil.iter().enumerate().map(|(i, n)| (format!("l{i}"), json!(n))).collect();
                    json!({"features": [{"id": 3, "type": "frame_member", "definition": {"body_name": "Rohr 40x40x2", "names": n, "profile": {"profile": {"kind": "bar"}}}}]})
                }
                "frame.profile.properties" => json!({"area": 1600.0}),
                "model.edges" => self.koerper.iter().find(|k| k.0 == text("body")).unwrap().1 .0.clone(),
                "model.faces" => self.koerper.iter().find(|k| k.0 == text("body")).unwrap().1 .1.clone(),
                "storage.get" => json!({"document": self.speicher}),
                "storage.set" => { self.speicher = p["document"].clone(); json!({}) }
                "drawing.open" => {
                    self.offen = Some(text("drawing"));
                    let auf = |b: &str| self.notizen.iter().filter(|n| n.1["blatt"] == b && n.1["nummer"].is_null()).map(|n| n.0.clone()).collect::<Vec<_>>();
                    let blatt = |id: &str| json!({"id": id, "name": id, "size_mm": [420.0, if self.hoch { 2000.0 } else { 297.0 }], "notes": auf(id),
                        "margins": {"left_mm": 10.0, "right_mm": 10.0, "top_mm": 10.0, "bottom_mm": 10.0}, "title_block": {"size_mm": [180.0, 55.0]},
                        "views": if id == "b1" { self.ansichten.iter().enumerate().map(|(i, v)| {
                            // Notizen an einer Ansicht führt SolidCraft bei der Ansicht, nicht beim Blatt.
                            let n: Vec<_> = self.notizen.iter().filter(|n| i == 0 && n.1["nummer"].is_string()).map(|n| n.0.clone()).collect();
                            json!({"id": v["view"], "label": v["view"], "notes": n})
                        }).collect() } else { vec![] }});
                    json!({"sheets": [blatt("b1"), blatt("b2")], "symbols": self.symbole.iter().map(|s| json!({"id": s.0, "name": s.1 .0})).collect::<Vec<_>>()})
                }
                "drawing.view.inspect" => self.ansichten.iter().find(|v| v["view"] == text("view").as_str()).unwrap().clone(),
                "drawing.close" => { self.offen = None; json!({}) }
                "drawing.note.add" if p["anchor"]["edge"].is_object() => {
                    let k = &p["anchor"]["edge"]["edge"];
                    if k["body"] == self.stur {
                        return Err(Fehler::Befehl(b.into(), "abgewiesen".into()));
                    }
                    let id = self.id("n");
                    self.notizen.insert(id.clone(), json!({"blatt": "b1", "nummer": p["content"], "koerper": k["body"], "cap": p["cap_mm"]}));
                    json!({"note": id})
                }
                "drawing.note.add" => {
                    let id = self.id("n");
                    let t = text("content");
                    let cap = p["cap_mm"].as_f64().unwrap();
                    if !self.schriften.contains(&cap) { self.schriften.push(cap) }
                    let breit = t.lines().map(|l| l.chars().count()).max().unwrap() as f64 * 2.0;
                    let hoch = cap + 1.68 * cap * (t.split('\n').count() - 1) as f64;
                    self.notizen.insert(id.clone(), json!({"blatt": p["anchor"]["sheet"], "text": t, "at": p["at"]}));
                    json!({"note": id, "layout": {"text_box": [[20.0, 20.0 - hoch / 2.0], [20.0 + breit, 20.0 + hoch / 2.0]]}})
                }
                "drawing.note.edit" => {
                    let n = self.notizen.get_mut(&text("note")).expect("Notiz");
                    n["at"] = p["set"]["at"].clone();
                    json!({})
                }
                "drawing.note.delete" => { self.notizen.remove(&text("note")).expect("Notiz da"); json!({}) }
                "drawing.symbol.define" => {
                    if self.symbole.values().any(|s| s.0 == text("name")) {
                        return Err(Fehler::Befehl(b.into(), "Name vergeben".into()));
                    }
                    let id = self.id("s");
                    self.symbole.insert(id.clone(), (text("name"), p["pieces"].as_array().unwrap().len(), vec![]));
                    json!({"symbol": id})
                }
                "drawing.symbol.place" => {
                    self.symbole.get_mut(&text("symbol")).expect("Symbol").2.push(p["anchor"]["sheet"].as_str().unwrap().into());
                    json!({})
                }
                "drawing.symbol.delete" => { self.symbole.remove(&text("symbol")).expect("Symbol da"); json!({}) }
                _ => json!({}),
            })
        }
    }

    fn rohr(l: f64, o: [f64; 2], u: [f64; 2]) -> (Value, Value) {
        prisma(&rechteck(40.0, 40.0), l, o, u)
    }
    /// Ohne Angabe Deutsch, damit die Tests die deutschen Feldnamen und Texte prüfen.
    fn pruefe(p: &Value) -> Result<Auftrag, Fehler> {
        let mut p = p.clone();
        p.as_object_mut().unwrap().entry("sprache").or_insert(json!("de"));
        super::pruefe(&p)
    }
    fn auftrag(p: Value) -> Auftrag {
        pruefe(&p).unwrap()
    }
    fn rahmen() -> Attrappe {
        let mut a = Attrappe::neu(&[
            ("Rohr 40x40x2", rohr(500.0, [1.0, 0.0], [-1.0, 0.0]), "Default"),
            ("Rohr 40x40x2 (2)", rohr(500.0, [-1.0, 0.0], [1.0, 0.0]), "Default"),
            ("Rohr 40x40x2 (3)", rohr(800.0, [0.0, 0.0], [0.0, 0.0]), "Default"),
            ("Platte", rohr(5.0, [0.0, 0.0], [0.0, 0.0]), "Default"),
        ]);
        a.koerper[3].1 .1["faces"].as_array_mut().unwrap().iter_mut().for_each(|f| f["name"] = json!("F9:x"));
        a.koerper[0].1 .1["faces"].as_array_mut().unwrap().iter_mut().for_each(|f| f["name"] = json!("F3:l0:face:1"));
        a
    }
    fn laufe(a: &mut Attrappe, p: Value) -> Result<Value, Fehler> {
        baue(&auftrag(p), &mut |b, v| a.ruf(b, v))
    }

    #[test]
    fn fasst_gleiche_zusammen_und_zeigt_hinweise() {
        let mut a = rahmen();
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert_eq!(r["zeilen"], json!([
            ["1", "1", "Rohr 40x40x2", "800,0", "0° / 0°", "", "", ""],
            ["2", "2", "Rohr 40x40x2", "540,0", "45,0° / 45,0°", "gegengleich", "", ""],
            ["3", "1", "Platte", "", "", "kein Rahmenprofil – Modell prüfen", "", ""]]));
        assert_eq!(a.offen, None, "Zeichnung wieder zu");
        // 9 Notizen, 5 waagrechte + 9 senkrechte Linien
        assert_eq!((a.notizen.len(), a.symbole.values().map(|s| s.1).sum::<usize>()), (9, 14));
    }

    #[test]
    fn werkstoff_und_gewicht_nur_wenn_zugewiesen() {
        let mut a = rahmen();
        a.koerper[2].3 = "Steel";
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert_eq!((&r["zeilen"][0][6], &r["zeilen"][0][7]), (&json!("Steel"), &json!("1,23")));
        assert_eq!((&r["zeilen"][1][6], &r["zeilen"][1][7]), (&json!(""), &json!("")));
    }

    #[test]
    fn zweiter_lauf_ersetzt_auch_auf_anderem_blatt() {
        let mut a = rahmen();
        a.notizen.insert("fremd".into(), json!({"blatt": "b1", "text": "von Hand"}));
        laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        // Fremde Symbole bleiben, auch eines mit demselben Namen.
        a.symbole.insert("fremd".into(), ("Pfeil".into(), 1, vec!["b1".into()]));
        laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert_eq!((a.notizen.len(), a.symbole.len()), (10, 2), "Fremdes bleibt, Eigenes ersetzt");
        laufe(&mut a, json!({"zeichnung": "z1", "blatt": 2})).unwrap();
        assert_eq!(a.notizen.values().filter(|n| n["blatt"] == "b2").count(), 9);
        assert!(a.notizen.contains_key("fremd") && a.notizen.len() == 10);
        let eigen: Vec<_> = a.symbole.values().filter(|s| s.0 == SYMBOL).collect();
        assert_eq!((a.symbole.len(), eigen.len(), &eigen[0].2), (2, 1, &vec!["b2".to_string()]));
    }

    /// Alle Rohre der Attrappe liegen übereinander längs z; hier zählt nur, was gesetzt wird.
    fn mit_ansicht() -> Attrappe {
        let mut a = rahmen();
        let namen: Vec<String> = a.koerper.iter().map(|k| k.0.clone()).collect();
        let namen: Vec<&str> = namen.iter().map(String::as_str).collect();
        // Schräg um z gedreht, damit man auf kein Teil genau von der Stirn schaut.
        a.ansichten = vec![ansicht("Vorn", [0.6, 0.8, 0.0], [0.8, -0.6, 0.0], 0.0, &namen)];
        a
    }
    fn nummern(a: &Attrappe) -> Vec<(String, String)> {
        let t = |v: &Value| v.as_str().unwrap().to_string();
        let mut n: Vec<_> = a.notizen.values().filter(|n| n["nummer"].is_string()).map(|n| (t(&n["koerper"]), t(&n["nummer"]))).collect();
        n.sort();
        n
    }

    #[test]
    fn positionsnummern_passen_zur_tabelle_und_werden_ersetzt() {
        let mut a = mit_ansicht();
        let soll: Vec<(String, String)> = [("Platte", "③"), ("Rohr 40x40x2", "②"), ("Rohr 40x40x2 (2)", "②"), ("Rohr 40x40x2 (3)", "①")]
            .map(|(k, n)| (k.into(), n.into())).to_vec();
        for _ in 0..2 {
            let r = laufe(&mut a, json!({"zeichnung": "z1", "platz": "oben_links"})).unwrap();
            assert!(r["meldung"].as_str().unwrap().ends_with("4 Positionsnummern in Ansicht „Vorn“."), "{r}");
            assert_eq!((nummern(&a), a.notizen.len()), (soll.clone(), 13));
        }
        laufe(&mut a, json!({"zeichnung": "z1", "platz": "oben_links", "nummern": "aus", "schrift": "1.8"})).unwrap();
        assert_eq!(a.notizen.len(), 9, "alte Nummern weg");
        assert_eq!(dialog(&mut |b, v| a.ruf(b, v), None).unwrap()["nummern"], json!({"default": "aus"}));
        laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        laufe(&mut a, json!({"zeichnung": "z1", "platz": "entfernen"})).unwrap();
        assert!(a.notizen.is_empty());
    }

    #[test]
    fn positionsnummern_mit_hinweis_statt_abbruch() {
        let mut a = mit_ansicht();
        a.stur = "Platte";
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert!(r["meldung"].as_str().unwrap().ends_with("3 Positionsnummern in Ansicht „Vorn“. Hinweis: 1 Teile ohne Nummer (dort verdeckt oder nicht gezeichnet)."), "{r}");
        // Blatt 2 hat keine Ansicht: Tabelle ja, Nummern nein.
        let r = laufe(&mut a, json!({"zeichnung": "z1", "blatt": 2})).unwrap();
        assert!(r["meldung"].as_str().unwrap().contains("keine passende Ansicht") && nummern(&a).is_empty());
        // Raumbild verlangt, aber keines da: Abbruch, die alte Tabelle bleibt.
        assert!(matches!(laufe(&mut a, json!({"zeichnung": "z1", "nummern": "raumbild"})), Err(Fehler::Eingabe(f, _)) if f == "nummern"));
        assert_eq!(a.notizen.len(), 9);
        assert!(matches!(pruefe(&json!({"nummern": "x"})), Err(Fehler::Eingabe(f, _)) if f == "nummern"));
    }

    #[test]
    fn unten_links_ragt_nicht_ins_schriftfeld() {
        let blatt = json!({"size_mm": [420.0, 297.0], "margins": {"left_mm": 10.0, "right_mm": 10.0, "top_mm": 10.0, "bottom_mm": 10.0},
            "title_block": {"size_mm": [180.0, 55.0]}});
        let a = |p: &str| pruefe(&json!({"platz": p})).unwrap();
        // Frei sind 420 - 10 - 180 = 230 mm bis zum Schriftfeld, links gehen Rand und RAND ab.
        let frei = 230.0 - 10.0 - RAND;
        assert!(ecke(&a("unten_links"), &blatt, frei, 24.0).is_ok());
        assert!(matches!(ecke(&a("unten_links"), &blatt, frei + 0.1, 24.0), Err(Fehler::Eingabe(g, _)) if g == "platz"));
        assert!(ecke(&a("oben_links"), &blatt, frei + 0.1, 24.0).is_ok());
        for (p, geht) in [("oben_rechts", false), ("oben_links", true), ("ueber_schriftfeld", false)] {
            assert_eq!(ecke(&a(p), &blatt, 200.0, 230.0).is_ok(), geht, "hohe Tabelle {p}");
        }
    }

    #[test]
    fn schrift_und_fussnote_waehlbar() {
        let mut a = rahmen();
        let klein = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        let texte = |a: &Attrappe| a.notizen.values().map(|n| n["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(texte(&a).contains(&FUSSNOTE.to_string()));
        let gross = laufe(&mut a, json!({"zeichnung": "z1", "schrift": "5", "platz": "oben_links", "fussnote": true, "fussnote_text": " Alles in mm "})).unwrap();
        assert!(texte(&a).contains(&"Alles in mm".to_string()) && !texte(&a).contains(&FUSSNOTE.to_string()));
        assert_eq!(a.schriften, [2.5, 5.0]);
        // Die Attrappe liefert gleich breite Texte: breiter wird die Tabelle nur um den größeren Rand (16 × 1,5 mm).
        let breite = |r: &Value| r["groesse_mm"][0].as_f64().unwrap();
        assert!((breite(&gross) - breite(&klein) - 24.0).abs() < 1e-9);
        laufe(&mut a, json!({"zeichnung": "z1", "fussnote": false, "fussnote_text": "egal"})).unwrap();
        assert_eq!(a.notizen.len(), 8, "ohne Fußnote nur die acht Spalten");
        let d = dialog(&mut |b, v| a.ruf(b, v), None).unwrap();
        assert_eq!((&d["fussnote"], &d["fussnote_text"]), (&json!({"default": false}), &Value::Null));
        for (p, f) in [(json!({"schrift": "4"}), "schrift"), (json!({"fussnote_text": "x".repeat(201)}), "fussnote_text"), (json!({"fussnote_text": "a\nb"}), "fussnote_text")] {
            assert!(matches!(pruefe(&p), Err(Fehler::Eingabe(g, _)) if g == f), "{f}");
        }
    }

    #[test]
    fn tabelle_entfernen_loescht_nur_eigenes() {
        let weg = json!({"zeichnung": "z1", "blatt": 9, "platz": "entfernen"});
        let mut a = rahmen();
        assert!(matches!(laufe(&mut a, weg.clone()), Err(Fehler::Eingabe(f, _)) if f == "platz"), "noch keine da");
        a.notizen.insert("fremd".into(), json!({"blatt": "b1", "text": "von Hand"}));
        a.symbole.insert("fremd".into(), ("Pfeil".into(), 1, vec!["b1".into()]));
        for von_hand in [false, true] {
            laufe(&mut a, json!({"zeichnung": "z1", "blatt": 2, "platz": "oben_links"})).unwrap();
            if von_hand {
                a.notizen.retain(|n, _| n == "fremd"); // Texte gelöscht, Linien noch da
            }
            a.offen = Some("z2".into());
            assert_eq!(laufe(&mut a, weg.clone()).unwrap()["meldung"], "Tabelle entfernt.");
            assert_eq!((a.notizen.len(), a.symbole.len(), a.offen.as_deref()), (1, 1, Some("z2")));
        }
        assert!(laufe(&mut a, weg).is_err(), "zweites Mal: nichts mehr da");
        // Der Dialog schlägt weiter den letzten Platz vor, nicht das Entfernen.
        assert_eq!(dialog(&mut |b, v| a.ruf(b, v), None).unwrap()["platz"], json!({"default": "oben_links"}));
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert!(r["meldung"].as_str().unwrap().contains("neu angelegt"));
    }

    #[test]
    fn fremdes_symbol_mit_gleichem_namen_stoert_nicht() {
        let mut a = rahmen();
        a.symbole.insert("fremd".into(), (SYMBOL.into(), 1, vec![]));
        for _ in 0..2 {
            laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
            let mut namen: Vec<_> = a.symbole.values().map(|s| s.0.clone()).collect();
            namen.sort();
            assert_eq!(namen, [SYMBOL.to_string(), format!("{SYMBOL} (2)")]);
        }
    }

    #[test]
    fn von_hand_geloeschtes_stoert_nicht() {
        let mut a = rahmen();
        laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        a.notizen.clear();
        a.symbole.clear();
        laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert_eq!((a.notizen.len(), a.symbole.len()), (9, 1));
    }

    #[test]
    fn vorher_offene_zeichnung_bleibt_offen() {
        for offen in ["z1", "z2"] {
            let mut a = rahmen();
            a.offen = Some(offen.into());
            laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
            assert_eq!(a.offen.as_deref(), Some(offen));
        }
    }

    #[test]
    fn spiegelteile_werden_nicht_vermischt() {
        let mut a = Attrappe::neu(&[
            ("Rohr 40x40x2", rohr(500.0, [0.0, 1.0], [1.0, 0.0]), "Default"),
            ("Rohr 40x40x2 (2)", rohr(500.0, [0.0, -1.0], [1.0, 0.0]), "Default")]);
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        let l: Vec<&str> = r["zeilen"].as_array().unwrap().iter().map(|z| z[5].as_str().unwrap()).collect();
        assert!(l.contains(&"verdreht +90°") && l.contains(&"verdreht −90°"), "{l:?}");
    }

    #[test]
    fn gleicher_text_aber_anderes_teil_wird_benannt() {
        let mut a = Attrappe::neu(&[
            ("Rohr 40x40x2", rohr(500.0, [0.0, 0.0], [0.0, 0.0]), "Default"),
            ("Rohr 40x40x2 (2)", rohr(500.0, [0.0, 0.0], [0.0, 0.0]), "Default")]);
        a.koerper[1].2 = 900.0;
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert_eq!(r["zeilen"][1][5], "andere Ausführung – Modell prüfen");
    }

    #[test]
    fn eingaben() {
        let feld = |p: Value| match laufe(&mut rahmen(), p) { Err(Fehler::Eingabe(f, _)) => f, r => panic!("{r:?}") };
        assert_eq!(feld(json!({})), "zeichnung"); // zwei Zeichnungen, keine offen, keine Wahl
        assert_eq!(feld(json!({"zeichnung": "gibtsnicht"})), "zeichnung");
        assert_eq!(feld(json!({"zeichnung": "z1", "blatt": 3})), "blatt");
        assert!(matches!(pruefe(&json!({"blatt": 0})), Err(Fehler::Eingabe(f, _)) if f == "blatt"));
        let mut a = rahmen();
        a.offen = Some("z2".into());
        assert_eq!(laufe(&mut a, json!({})).unwrap()["zeichnung"], "Andere", "leer nimmt die offene Zeichnung");
        assert_eq!(feld(json!({"zeichnung": "z1", "platz": "frei", "x": 400, "y": 60})), "platz");
        assert!(matches!(pruefe(&json!({"platz": "frei", "x": 1})), Err(Fehler::Eingabe(f, _)) if f == "y"));
        assert!(matches!(pruefe(&json!({"platz": "mitte"})), Err(Fehler::Eingabe(f, _)) if f == "platz"));
        assert!(laufe(&mut rahmen(), json!({"zeichnung": "Rahmen", "blatt": 2})).is_ok());
    }

    #[test]
    fn plaetze_liegen_im_rahmen_und_ueber_dem_schriftfeld() {
        for (p, _, _) in PLAETZE.iter().filter(|p| ![ENTFERNEN, "frei"].contains(&p.0)) {
            let r = laufe(&mut rahmen(), json!({"zeichnung": "z1", "platz": p})).unwrap();
            let z = |v: &Value| v.as_f64().unwrap();
            let (x, y, b, h) = (z(&r["ecke_mm"][0]), z(&r["ecke_mm"][1]), z(&r["groesse_mm"][0]), z(&r["groesse_mm"][1]));
            assert!(x >= 15.0 - 1e-9 && x + b <= 405.0 + 1e-9 && y <= 282.0 + 1e-9 && y - h >= 15.0, "{p}: {r}");
            if *p == "ueber_schriftfeld" {
                assert!(y - h >= 70.0, "{y} {h}");
            }
        }
    }

    #[test]
    fn aufrufe_bleiben_unter_der_grenze() {
        let teile = |n: usize, versch: bool| -> Vec<(String, (Value, Value), &'static str)> {
            (0..n).map(|i| (format!("Rohr {i}"), rohr(300.0 + if versch { i as f64 } else { 0.0 }, [0.0, 0.0], [0.0, 0.0]), "Default")).collect()
        };
        let neu = |t: &[(String, (Value, Value), &'static str)]| {
            let mut a = Attrappe::neu(&t.iter().map(|x| (x.0.as_str(), x.1.clone(), x.2)).collect::<Vec<_>>());
            a.hoch = true; // Blatt groß genug für jede Tabelle
            a
        };
        let zu_gross = |r: Result<Value, Fehler>| matches!(r, Err(Fehler::Befehl(_, t)) if t.contains("Zu groß"));
        let mut gelungen = 0;
        for n in 30..=112 {
            for versch in [true, false] {
                let mut a = neu(&teile(n, versch));
                let namen: Vec<String> = a.koerper.iter().map(|k| k.0.clone()).collect();
                let namen: Vec<&str> = namen.iter().map(String::as_str).collect();
                a.ansichten = (0..4).map(|i| ansicht(&format!("v{i}"), [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.0, &namen)).collect();
                for lauf in 0..2 {
                    a.aufrufe.clear();
                    let r = laufe(&mut a, json!({"zeichnung": "z1"}));
                    assert!(a.aufrufe.len() <= MAX_AUFRUFE, "{n} Körper, Lauf {lauf}: {}", a.aufrufe.len());
                    if let Ok(r) = &r {
                        gelungen += 1;
                        let ohne = r["meldung"].as_str().unwrap().contains("zu viele Teile");
                        // Beide Läufe entscheiden gleich, und die Grenze liegt dort, wo das README sie nennt.
                        assert_eq!((ohne, nummern(&a).len()), if n > 53 { (true, 0) } else { (false, n) }, "{n}, Lauf {lauf}");
                    } else {
                        assert!(zu_gross(r), "{n}");
                        assert!(lauf == 0, "{n}: Ersetzen scheitert, obwohl der erste Lauf ging");
                        assert!(a.notizen.is_empty());
                        break;
                    }
                }
            }
        }
        assert!(gelungen > 60, "{gelungen}");
        assert!(zu_gross(laufe(&mut neu(&teile(112, false)), json!({"zeichnung": "z1"}))));
    }

    #[test]
    fn werkzeugrohr_macht_die_platte_nicht_zum_profil() {
        let mut a = rahmen();
        // Eine kleine Fläche der Platte stammt vom Rohr (Ausschnitt).
        a.koerper[3].1 .1["faces"][0]["name"] = json!("F3:l0:face:1");
        let r = laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert_eq!(r["zeilen"][2][5], "kein Rahmenprofil – Modell prüfen");
    }

    #[test]
    fn dialog_schlaegt_letzte_wahl_vor() {
        let mut a = rahmen();
        assert_eq!(dialog(&mut |b, v| a.ruf(b, v), None).unwrap(), json!({}));
        laufe(&mut a, json!({"zeichnung": "z1", "blatt": 2, "platz": "frei", "x": 20, "y": 100})).unwrap();
        a.aufrufe.clear();
        let d = dialog(&mut |b, v| a.ruf(b, v), None).unwrap();
        assert_eq!(d, json!({"zeichnung": {"default": "Rahmen"}, "blatt": {"default": 2}, "platz": {"default": "frei"},
            "x": {"default": 20.0}, "y": {"default": 100.0}, "schrift": {"default": "2.5"}, "fussnote": {"default": true},
            "nummern": {"default": "auto"}, "sprache": {"default": "de"},
            "zeichnung_en": {"default": "Rahmen"}, "blatt_en": {"default": 2}, "platz_en": {"default": "frei"}, "x_en": {"default": 20.0},
            "y_en": {"default": 100.0}, "schrift_en": {"default": "2.5"}, "fussnote_en": {"default": true}, "nummern_en": {"default": "auto"}}));
        assert_eq!(a.aufrufe, ["storage.get"], "drawing.* ist im Hook verboten");
    }

    #[test]
    fn englisch_ohne_deutsche_reste() {
        let mut a = mit_ansicht();
        a.stur = "Platte";
        let r = laufe(&mut a, json!({"sprache": "en", "zeichnung_en": "z1", "platz_en": "oben_links", "platz": "unten_links"})).unwrap();
        assert_eq!(r["zeilen"], json!([
            ["1", "1", "Rohr 40x40x2", "800.0", "0° / 0°", "", "", ""],
            ["2", "2", "Rohr 40x40x2", "540.0", "45.0° / 45.0°", "opposed", "", ""],
            ["3", "1", "Platte", "", "", "not a frame member – check model", "", ""]]));
        assert_eq!(r["meldung"], "Table with 3 items, 4 parts, newly created. 3 item numbers in view “Vorn”. Note: parts without a number: 1 (hidden or not drawn there).");
        assert_eq!((&r["kopf"][3], r["ecke_mm"][1].as_f64()), (&json!("Cut length"), Some(282.0)), "Felder der anderen Sprache zählen nicht");
        assert!(a.notizen.values().any(|n| n["text"] == FUSSNOTE_EN) && a.symbole.values().any(|s| s.0 == SYMBOL_EN));
        assert!(matches!(laufe(&mut a, json!({"sprache": "en", "zeichnung_en": "z1", "blatt_en": 7})), Err(Fehler::Eingabe(f, g)) if f == "blatt_en" && g.starts_with("There is no sheet 7")));
        // Umschalten ersetzt die englische Tabelle durch die deutsche.
        laufe(&mut a, json!({"zeichnung": "z1"})).unwrap();
        assert!(a.symbole.len() == 1 && a.notizen.values().any(|n| n["text"] == FUSSNOTE) && !a.notizen.values().any(|n| n["text"] == FUSSNOTE_EN));
        let ohne = super::pruefe(&json!({})).unwrap();
        assert_eq!((ohne.sprache, ohne.fussnote.as_str()), ("en", FUSSNOTE_EN), "wie der Vorgabewert im Dialog");
        assert!(matches!(pruefe(&json!({"sprache": "fr"})), Err(Fehler::Eingabe(f, _)) if f == "sprache"));
    }

    #[test]
    fn dialog_merkt_sich_die_sprache() {
        let mut a = rahmen();
        let d = |a: &mut Attrappe, g: Option<&str>| dialog(&mut |b, v| a.ruf(b, v), g).unwrap()["sprache"]["default"].clone();
        assert_eq!((d(&mut a, None), d(&mut a, Some("en")), d(&mut a, Some("xx"))), (Value::Null, json!("en"), Value::Null));
        laufe(&mut a, json!({"sprache": "en", "zeichnung_en": "z1"})).unwrap();
        assert_eq!(d(&mut a, Some("de")), "en", "die Konstruktion geht vor");
        a.speicher["zuletzt"].as_object_mut().unwrap().remove("sprache");
        assert_eq!(d(&mut a, Some("en")), "de", "Stand vor der Sprachwahl");
        // Die alte Fassung merkte sich auch den Standardtext; er darf nicht in die andere Sprache rutschen.
        a.speicher["zuletzt"]["fussnote_text"] = json!(FUSSNOTE);
        assert_eq!(dialog(&mut |b, v| a.ruf(b, v), None).unwrap()["fussnote_text_en"], Value::Null);
    }

    #[test]
    fn beide_sprachen_haben_dieselben_felder() {
        let s = schema();
        let e = s["properties"].as_object().unwrap();
        assert_eq!(e.len(), 1 + 2 * FELDER.len());
        for f in FELDER {
            let (d, n) = (&e[f], &e[&feldname(f, true)]);
            assert!(d["title"] != n["title"] && d["type"] == n["type"], "{f}");
            let werte = |v: &Value| v["oneOf"].as_array().map(|o| o.iter().map(|w| w["const"].clone()).collect::<Vec<_>>());
            assert_eq!(werte(d), werte(n));
            for (feld, en, liste) in [(d, false, "de"), (n, true, "en")] {
                let soll = match f {
                    "x" | "y" => json!({"field": if en { "platz_en" } else { "platz" }, "eq": "frei"}),
                    "fussnote_text" => json!({"field": if en { "fussnote_en" } else { "fussnote" }, "eq": true}),
                    _ => json!({"field": "sprache", "eq": liste}),
                };
                assert_eq!(feld["x-solidcraft-visible-when"], soll, "{f} {liste}");
            }
        }
        let titel = |f: &str| e[f]["oneOf"].as_array().unwrap().iter().map(|w| w["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!((titel("platz")[0].as_str(), titel("platz_en")[0].as_str()), ("Unten links", "Lower left"));
        assert_eq!((titel("nummern")[2].as_str(), titel("nummern_en")[2].as_str()), ("Keine", "No item numbers"));
        assert_eq!((titel("schrift")[1].as_str(), titel("schrift_en")[1].as_str()), ("2,5 mm", "2.5 mm"));
        assert_eq!((&e["fussnote_text"]["default"], &e["fussnote_text_en"]["default"]), (&json!(FUSSNOTE), &json!(FUSSNOTE_EN)));
        assert_eq!(s["required"], json!(["platz", "platz_en"]));
        // Gefunden im Wörterbuch von 0.71.0 (assets/locales/en.json), am Bildschirm deutsch angezeigt.
        let kennt = ["drawing", "none", "bottom left", "bottom right", "top left", "top right"];
        for f in FELDER {
            let n = &e[&feldname(f, true)];
            let titel = n["oneOf"].as_array().into_iter().flatten().map(|w| &w["title"]).chain([&n["title"]]);
            for t in titel {
                assert!(!kennt.contains(&t.as_str().unwrap().to_lowercase().as_str()), "{t} übersetzt SolidCraft");
            }
        }
    }

    /// Alle Textpaare `t("…", "…")`, `tf!("…", "…")` und `("…", "…")` aus dem Quelltext: Das Englische ist nie das
    /// deutsche Wort und enthält keine Umlaute oder deutschen Anführungszeichen.
    #[test]
    fn jedes_textpaar_ist_uebersetzt() {
        fn wort(s: &str) -> Option<(&str, &str)> {
            let s = s.trim_start().strip_prefix('"')?;
            let i = s.find('"')?;
            Some((&s[..i], &s[i + 1..]))
        }
        let mut paare = 0;
        for quelle in [include_str!("liste.rs"), include_str!("mass.rs"), include_str!("lib.rs")] {
            let code = quelle.split("mod tests").next().unwrap();
            for (i, _) in code.match_indices("(\"") {
                let Some((de, rest)) = wort(&code[i + 1..]) else { continue };
                let Some((en, rest)) = rest.strip_prefix(',').and_then(wort) else { continue };
                // Auswahl: (Wert, deutsch, englisch)
                let (de, en) = rest.strip_prefix(", \"").and_then(|r| r.split_once('"')).map_or((de, en), |(e, _)| (en, e));
                if ["5 mm", "frei"].contains(&de) || de.starts_with("drawing.") || de.starts_with("Fehler") {
                    continue;
                }
                paare += 1;
                assert!(de != en && !en.contains(['ä', 'ö', 'ü', 'Ä', 'Ö', 'Ü', 'ß', '„']), "{de} → {en}");
            }
        }
        assert!(paare > 60, "{paare}");
        // Die Probe misst die Spitzenlage auf Deutsch, die Zuordnung steht hier.
        for p in [r#"("Spitze am Schenkelende", "tip at leg end")"#, r#"("Spitze an der Ferse", "tip at heel")"#,
                  r#"("Spitze an den Flanschenden", "tip at flange ends")"#, r#"("Spitze am Steg", "tip at web")"#] {
            assert!(include_str!("mass.rs").contains(p), "{p}");
        }
    }

    #[test]
    fn manifest_passt() {
        let m = manifest("0.1.0");
        assert!(serde_json::to_string(&m).unwrap().len() < 16 * 1024);
        assert!(m["description"].as_str().unwrap().chars().count() <= 240, "Grenze von SolidCraft");
        assert_eq!(m["runtime"]["commands"], json!(BEFEHLE));
        assert_eq!(m["runtime"]["entries"][0]["input_schema"]["x-solidcraft-preview"], json!(false));
    }

    #[test]
    fn zahlen_und_namen() {
        assert_eq!((de(829.949, 1).as_str(), de(-0.01, 1).as_str(), de(6.375, 2).as_str()), ("829,9", "0,0", "6,38"));
        assert_eq!(ohne_nummer("Rohr 40x40x2 (12)"), "Rohr 40x40x2");
        assert_eq!(ohne_nummer("Rohr (verzinkt)"), "Rohr (verzinkt)");
        assert_eq!(ohne_nummer("Rohr ()"), "Rohr ()");
        assert_eq!(ohne_nummer("Platte (2) (Halter:3)"), "Platte");
        assert_eq!(ohne_nummer("Platte (2) (Platte (2):2)"), "Platte");
    }
}
