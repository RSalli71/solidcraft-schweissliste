//! Messlogik: Sägelänge, Schnittwinkel und Lage der Schnitte aus Kanten und Flächen eines Körpers.
//!
//! Sägelänge = Spitze zu Spitze entlang der Rohrachse. Winkel = Abweichung vom geraden Schnitt.
use serde_json::Value;

pub type V3 = [f64; 3];

/// Unter diesem Winkel (Grad) gilt ein Schnitt als gerade.
pub const GERADE: f64 = 0.05;
/// Richtungen gelten als quer/längs, wenn das Skalarprodukt höchstens so weit abweicht.
const RICHTUNG: f64 = 1e-4;
/// Lagevergleich in mm.
const NAH: f64 = 0.01;

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn plus(a: V3, b: V3, f: f64) -> V3 {
    [a[0] + f * b[0], a[1] + f * b[1], a[2] + f * b[2]]
}
pub fn mal(a: V3, f: f64) -> V3 {
    [a[0] * f, a[1] * f, a[2] * f]
}
pub fn kreuz(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn betrag(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn einheit(a: V3) -> Option<V3> {
    let n = betrag(a);
    (n > 1e-9).then(|| mal(a, 1.0 / n))
}
fn quer(p: V3, achse: V3) -> V3 {
    plus(p, achse, -dot(p, achse))
}

#[derive(Clone, Debug)]
pub struct Kante {
    pub start: V3,
    pub mitte: V3,
    pub ende: V3,
    pub laenge: f64,
}

#[derive(Clone, Debug)]
pub enum Form {
    Ebene(V3),
    Zylinder { achse: V3, ursprung: V3, radius: f64 },
    Andere,
}

#[derive(Clone, Debug)]
pub struct Flaeche {
    pub name: String,
    pub inhalt: f64,
    pub schwerpunkt: V3,
    pub form: Form,
}

fn punkt(v: &Value) -> Option<V3> {
    let a = v.as_array().filter(|a| a.len() == 3)?;
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

/// Liest die Antwort von `model.edges`; None, wenn ein erwartetes Feld fehlt.
pub fn kanten(v: &Value) -> Option<Vec<Kante>> {
    v["edges"].as_array()?.iter().map(|e| {
        Some(Kante { start: punkt(&e["start"])?, mitte: punkt(&e["mid"])?, ende: punkt(&e["end"])?, laenge: e["length"].as_f64()? })
    }).collect()
}

/// Liest die Antwort von `model.faces`; None, wenn ein erwartetes Feld fehlt.
pub fn flaechen(v: &Value) -> Option<Vec<Flaeche>> {
    v["faces"].as_array()?.iter().map(|f| {
        let form = match f["surface_type"].as_str()? {
            "plane" => Form::Ebene(einheit(punkt(&f["plane_normal"])?)?),
            "cylinder" => {
                let z = &f["cylinder"];
                Form::Zylinder { achse: einheit(punkt(&z["axis"])?)?, ursprung: punkt(&z["origin"])?, radius: z["radius"].as_f64()? }
            }
            _ => Form::Andere,
        };
        Some(Flaeche {
            name: f["name"].as_str().unwrap_or("").to_string(),
            inhalt: f["area"].as_f64()?,
            schwerpunkt: punkt(&f["centroid"])?,
            form,
        })
    }).collect()
}

/// Auf welcher Seite des Profils die Schräge zu sehen ist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seite {
    /// Egal: gerader Schnitt, Rundrohr oder flach auf eine Seite des Quadratrohrs.
    Egal,
    /// Schräge läuft über die Seite mit dieser Breite (mm).
    Breite(f64),
    /// Beide Breiten gleich, die Seiten aber nicht (HEB mit h = b, gleichschenkliger Winkel).
    Unklar,
    /// Schnitt nicht parallel zu einer Profilseite.
    Eck,
}

/// Profilart, soweit sie für die Drehlage zählt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Art {
    Winkel,
    U,
    I,
    /// Rechteck, Quadrat, rund oder eigener Querschnitt: Symmetrie aus dem Umriss bestimmen.
    Andere,
}

/// Ein Rohrende: Winkel und Drehlage `phi` des Schnitts, von außen auf dieses Ende gesehen,
/// gemessen ab einer festen Richtung des Querschnitts. `takt`: nach so viel Grad sieht der Querschnitt
/// wieder gleich aus (360 Winkel/U, 180 I und Rechteck, 90 Quadrat). None beim geraden Schnitt oder Rundrohr.
#[derive(Clone, Copy, Debug)]
pub struct Ende {
    pub winkel: f64,
    pub phi: Option<f64>,
    pub takt: f64,
    pub seite: Seite,
    /// Winkel und U: an welcher Kante des Profils die Spitze liegt.
    /// Text (deutsch, englisch).
    pub spitze: Option<(&'static str, &'static str)>,
    /// Ungleichschenkliger Winkel: ±1, je nachdem ob der lange Schenkel von außen gesehen links oder rechts
    /// der Ferse liegt. Er lässt sich nicht wenden, seine Enden sind also nie vertauschbar. Sonst 0.
    sinn: i8,
}

#[derive(Clone, Debug)]
pub enum Schnitt {
    /// Zwei ebene Schnitte. `versatz`: Drehwinkel zwischen den Schnitten in Grad, vorzeichenrichtig
    /// (0 = parallel, ±180 = gegengleich); None, wenn ein Ende gerade ist.
    Gerade { enden: [Ende; 2], versatz: Option<f64>, bearbeitet: bool },
    /// Mehr oder andere als zwei ebene Schnitte (ausgeklinkt).
    Ausgeklinkt,
}

#[derive(Clone, Debug)]
pub struct Mass {
    /// None, wenn eine Kurve die Spitze bildet, deren Lage sich nicht sicher bestimmen lässt.
    pub laenge: Option<f64>,
    pub schnitt: Schnitt,
    /// Querschnitt weicht vom Sollprofil ab (längs geschlitzt, halbiert) oder ist nicht prüfbar.
    pub querschnitt_unklar: bool,
    /// Flächen als (Inhalt, Lage längs), nur zum Vergleich bearbeiteter Teile.
    merkmale: Vec<(f64, f64)>,
    spanne: f64,
}

/// Rohrachse: die Richtung, zu der die meiste Fläche längs liegt. `querschnitt` (mm²) schließt bei
/// kurzen Stücken die falschen Richtungen aus.
pub fn achse(kanten: &[Kante], flaechen: &[Flaeche], querschnitt: Option<f64>) -> Option<V3> {
    let mut richtungen: Vec<V3> = Vec::new();
    let mut dazu = |r: V3| {
        if !richtungen.iter().any(|x| dot(*x, r).abs() > 1.0 - 1e-9) {
            richtungen.push(r);
        }
    };
    for k in kanten {
        let d = plus(k.ende, k.start, -1.0);
        // Nur gerade Kanten: Sehne = Länge.
        if (betrag(d) - k.laenge).abs() < 1e-6 * k.laenge.max(1.0) {
            if let Some(r) = einheit(d) {
                dazu(r);
            }
        }
    }
    for f in flaechen {
        if let Form::Zylinder { achse, .. } = f.form {
            dazu(achse);
        }
    }
    let laengs = |r: V3| -> f64 {
        flaechen.iter().filter(|f| ist_laengs(f, r)).map(|f| f.inhalt).sum()
    };
    let schnittflaeche = |r: V3| -> f64 {
        flaechen.iter().map(|f| if let Form::Ebene(n) = f.form { f.inhalt * dot(n, r).abs() } else { 0.0 }).sum::<f64>() / 2.0
    };
    let passend: Vec<V3> = match querschnitt {
        Some(q) => richtungen.iter().copied().filter(|r| (schnittflaeche(*r) - q).abs() < 1e-3 * q).collect(),
        None => vec![],
    };
    let auswahl = if passend.is_empty() { &richtungen } else { &passend };
    let mut beste: Option<(f64, V3)> = None;
    for r in auswahl {
        let l = laengs(*r);
        if beste.is_none_or(|(b, _)| l > b + 1e-6) {
            beste = Some((l, *r));
        }
    }
    beste.map(|b| b.1)
}

fn ist_laengs(f: &Flaeche, r: V3) -> bool {
    match f.form {
        Form::Ebene(n) => dot(n, r).abs() < RICHTUNG,
        Form::Zylinder { achse, .. } => dot(achse, r).abs() > 1.0 - RICHTUNG,
        Form::Andere => false,
    }
}

/// Bogen auf einem Zylinder längs der Achse, quer zur Achse gesehen.
#[derive(Clone, Copy)]
struct Bogen {
    mitte: V3,
    radius: f64,
    /// Startwinkel und Öffnung (0…360°] im Rahmen (e1, e2).
    start: f64,
    weite: f64,
}

struct Rahmen {
    achse: V3,
    e1: V3,
    e2: V3,
}

impl Rahmen {
    fn neu(achse: V3) -> Rahmen {
        let hilf = if achse[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let e1 = einheit(quer(hilf, achse)).unwrap_or([1.0, 0.0, 0.0]);
        Rahmen { achse, e1, e2: kreuz(achse, e1) }
    }
    fn richtung(&self, grad: f64) -> V3 {
        let r = grad.to_radians();
        plus(mal(self.e1, r.cos()), self.e2, r.sin())
    }
    fn grad(&self, v: V3) -> f64 {
        dot(v, self.e2).atan2(dot(v, self.e1)).to_degrees()
    }
}

fn ist_gerade(k: &Kante) -> bool {
    (betrag(plus(k.ende, k.start, -1.0)) - k.laenge).abs() < 1e-6 * k.laenge.max(1.0)
}

/// Bogen, auf dem die gebogene Kante quer zur Achse liegt; None, wenn sie auf keinem Rohrzylinder liegt.
fn bogen(k: &Kante, flaechen: &[Flaeche], r: &Rahmen) -> Option<Bogen> {
    flaechen.iter().find_map(|f| {
        let Form::Zylinder { achse, ursprung, radius } = f.form else { return None };
        if dot(achse, r.achse).abs() <= 1.0 - RICHTUNG {
            return None;
        }
        let mitte = quer(ursprung, r.achse);
        let arm = |p: V3| plus(quer(p, r.achse), mitte, -1.0);
        if [k.start, k.mitte, k.ende].iter().any(|p| (betrag(arm(*p)) - radius).abs() > NAH) {
            return None;
        }
        let (a, m, e) = (r.grad(arm(k.start)), r.grad(arm(k.mitte)), r.grad(arm(k.ende)));
        if betrag(plus(arm(k.start), arm(k.ende), -1.0)) < 1e-6 {
            return Some(Bogen { mitte, radius, start: a, weite: 360.0 });
        }
        let vor = (e - a).rem_euclid(360.0);
        // Der Mittelpunkt der Kante sagt, welcher der beiden Bögen gemeint ist.
        Some(if (m - a).rem_euclid(360.0) < vor {
            Bogen { mitte, radius, start: a, weite: vor }
        } else {
            Bogen { mitte, radius, start: e, weite: 360.0 - vor }
        })
    })
}

impl Bogen {
    /// Äußerster Punkt in Richtung `q`, wenn er auf dem Bogen liegt.
    fn aeusserster(&self, q: V3, r: &Rahmen) -> Option<V3> {
        let d = (r.grad(q) - self.start).rem_euclid(360.0);
        (d <= self.weite + 1e-6 || d > 360.0 - 1e-6).then(|| plus(self.mitte, q, self.radius))
    }
    /// Länge des Bogens in der Ebene mit Normale `n` (zur Probe, ob die Kante wirklich eben liegt).
    fn laenge(&self, n: V3, r: &Rahmen) -> f64 {
        const N: usize = 256;
        let steig = |g: f64| {
            let g = g.to_radians();
            let t = plus(mal(r.e1, -g.sin()), r.e2, g.cos());
            let h = -dot(n, t) / dot(n, r.achse);
            (1.0 + h * h).sqrt()
        };
        let schritt = self.weite / N as f64;
        (0..N).map(|i| steig(self.start + (i as f64 + 0.5) * schritt)).sum::<f64>() * schritt.to_radians() * self.radius
    }
}

/// Umriss des Querschnitts an einem Rohrende.
struct Umriss {
    ecken: Vec<V3>,
    strecken: Vec<(V3, V3)>,
    boegen: Vec<Bogen>,
}

impl Umriss {
    /// None, wenn eine gebogene Kante der Stirnfläche auf keinem Rohrzylinder liegt.
    fn neu(kanten: &[Kante], flaechen: &[Flaeche], n: V3, c: V3, r: &Rahmen) -> Option<Umriss> {
        let mut u = Umriss { ecken: vec![], strecken: vec![], boegen: vec![] };
        for k in kanten {
            if [k.start, k.mitte, k.ende].iter().any(|p| dot(n, plus(*p, c, -1.0)).abs() > NAH) {
                continue;
            }
            let (s, e) = (quer(k.start, r.achse), quer(k.ende, r.achse));
            u.ecken.extend([s, e]);
            if ist_gerade(k) { u.strecken.push((s, e)) } else { u.boegen.push(bogen(k, flaechen, r)?) }
        }
        (!u.ecken.is_empty()).then_some(u)
    }
    /// Größte Ausdehnung in Querrichtung `q`; Rundungen zählen nur, wo wirklich Material ist.
    fn stuetze(&self, q: V3, r: &Rahmen) -> f64 {
        self.ecken.iter().copied().chain(self.boegen.iter().filter_map(|b| b.aeusserster(q, r)))
            .map(|p| dot(p, q)).fold(f64::NEG_INFINITY, f64::max)
    }
    /// Wie viel weiter das Profil in Richtung `q` über den Schwerpunkt ragt als in die Gegenrichtung.
    fn ueberhang(&self, q: V3, schwerpunkt: V3, r: &Rahmen) -> f64 {
        self.stuetze(q, r) - self.stuetze(mal(q, -1.0), r) - 2.0 * dot(schwerpunkt, q)
    }
    fn breite(&self, q: V3, r: &Rahmen) -> f64 {
        self.stuetze(q, r) + self.stuetze(mal(q, -1.0), r)
    }
    /// Feste Richtung des Querschnitts (Grad im Rahmen) und Takt seiner Drehsymmetrie; None = rund.
    /// Winkel, U und I haben feste Symmetrie: Ihr Takt wird nie geraten, denn die Momente gehen zwischen
    /// den Größen durch null (UNP 260). Sonst über die Momente ∮ zᵏ ds um den Flächenschwerpunkt.
    fn bezug(&self, schwerpunkt: V3, r: &Rahmen, art: Art) -> Option<(f64, f64)> {
        let laengs = |(a, b): &(V3, V3)| plus(*b, *a, -1.0);
        match art {
            // Zu den Flanschenden: die Normale, in der das Profil am weitesten einseitig ausragt.
            Art::U => {
                return self.strecken.iter().filter_map(|s| einheit(kreuz(laengs(s), r.achse)))
                    .flat_map(|n| [n, mal(n, -1.0)])
                    .max_by(|x, y| self.ueberhang(*x, schwerpunkt, r).total_cmp(&self.ueberhang(*y, schwerpunkt, r)))
                    .map(|n| (r.grad(n), 360.0));
            }
            // Längs der längsten geraden Kante (Flanschaußenseite bzw. Steg).
            Art::I => {
                return self.strecken.iter().map(laengs).max_by(|x, y| betrag(*x).total_cmp(&betrag(*y)))
                    .map(|n| (r.grad(n), 180.0));
            }
            Art::Winkel | Art::Andere => {}
        }
        let mut punkte: Vec<(f64, f64, f64)> = vec![]; // x, y, Gewicht
        let mut dazu = |p: V3, w: f64| {
            let d = plus(p, schwerpunkt, -1.0);
            punkte.push((dot(d, r.e1), dot(d, r.e2), w));
        };
        const N: usize = 24;
        for (a, b) in &self.strecken {
            let l = betrag(plus(*b, *a, -1.0));
            for i in 0..N {
                let t = (i as f64 + 0.5) / N as f64;
                dazu(plus(mal(*a, 1.0 - t), *b, t), l / N as f64);
            }
        }
        for b in &self.boegen {
            for i in 0..2 * N {
                let g = b.start + b.weite * (i as f64 + 0.5) / (2 * N) as f64;
                dazu(plus(b.mitte, r.richtung(g), b.radius), b.radius * b.weite.to_radians() / (2 * N) as f64);
            }
        }
        for k in [1, 2, 4] {
            let (mut re, mut im, mut norm) = (0.0, 0.0, 0.0);
            for (x, y, w) in &punkte {
                let (b, g) = ((x * x + y * y).sqrt().powi(k), y.atan2(*x) * k as f64);
                re += w * b * g.cos();
                im += w * b * g.sin();
                norm += w * b;
            }
            if norm > 0.0 && (art == Art::Winkel || (re * re + im * im).sqrt() / norm > 2e-3) {
                return Some((im.atan2(re).to_degrees() / k as f64, 360.0 / k as f64));
            }
        }
        None
    }
}

/// Länge zwischen den äußersten Punkten längs der Achse. None, wenn eine gebogene Kante nicht
/// nachweislich eben auf einem Rohrzylinder liegt (Sattelschnitt): Ihre Spitze wäre geraten.
fn spanne_genau(kanten: &[Kante], flaechen: &[Flaeche], r: &Rahmen) -> Option<f64> {
    let (mut u, mut o) = (f64::MAX, f64::MIN);
    let mut dazu = |s: f64| {
        u = u.min(s);
        o = o.max(s);
    };
    for k in kanten {
        dazu(dot(k.start, r.achse));
        dazu(dot(k.ende, r.achse));
        if ist_gerade(k) {
            continue;
        }
        let b = bogen(k, flaechen, r)?;
        let ebenen = flaechen.iter().filter_map(|f| match f.form {
            Form::Ebene(n) if dot(n, r.achse).abs() >= RICHTUNG => Some((n, f.schwerpunkt)),
            _ => None,
        });
        let (n, c) = ebenen.into_iter().find(|(n, c)| {
            [k.start, k.mitte, k.ende].iter().all(|p| dot(*n, plus(*p, *c, -1.0)).abs() <= NAH)
                && (b.laenge(*n, r) - k.laenge).abs() < 1e-3 * k.laenge
        })?;
        if let Some(t) = einheit(quer(n, r.achse)) {
            for q in [t, mal(t, -1.0)] {
                if let Some(p) = b.aeusserster(q, r) {
                    dazu((dot(n, c) - dot(n, p)) / dot(n, r.achse));
                }
            }
        }
    }
    Some(o - u)
}

/// Winkel von `von` nach `nach` um `achse` in Grad (−180…180].
fn drehwinkel(von: V3, nach: V3, achse: V3) -> f64 {
    dot(kreuz(von, nach), achse).atan2(dot(von, nach)).to_degrees()
}

/// `querschnitt`: Sollfläche des Profils in mm².
pub fn messe(kanten: &[Kante], flaechen: &[Flaeche], querschnitt: Option<f64>, art: Art) -> Option<Mass> {
    let a = achse(kanten, flaechen, querschnitt)?;
    let r = Rahmen::neu(a);
    let lage: Vec<f64> = kanten.iter().flat_map(|k| [k.start, k.mitte, k.ende]).map(|p| dot(p, a)).collect();
    let (min, max) = lage.iter().fold((f64::MAX, f64::MIN), |(u, o), x| (u.min(*x), o.max(*x)));
    let merkmale: Vec<(f64, f64)> = flaechen.iter().map(|f| (f.inhalt, dot(f.schwerpunkt, a) - min)).collect();
    let ausgeklinkt = |merkmale| Some(Mass {
        laenge: spanne_genau(kanten, flaechen, &r), schnitt: Schnitt::Ausgeklinkt, querschnitt_unklar: false, merkmale, spanne: max - min,
    });

    // Stirnflächen: Ebenen, die nicht längs liegen. Normale nach außen = alle Ecken liegen dahinter.
    let mut oben = Vec::new();
    let mut unten = Vec::new();
    for f in flaechen {
        let Form::Ebene(n) = f.form else { continue };
        if dot(n, a).abs() < RICHTUNG {
            continue;
        }
        let hinter = |n: V3| kanten.iter().flat_map(|k| [k.start, k.mitte, k.ende]).all(|p| dot(n, p) <= dot(n, f.schwerpunkt) + NAH);
        let aussen = if hinter(n) { n } else if hinter(mal(n, -1.0)) { mal(n, -1.0) } else { return ausgeklinkt(merkmale) };
        if dot(aussen, a) > 0.0 { oben.push((aussen, f)) } else { unten.push((aussen, f)) }
    }
    let ([o], [u]) = (&oben[..], &unten[..]) else { return ausgeklinkt(merkmale) };
    let (Some(uo), Some(uu)) = (Umriss::neu(kanten, flaechen, o.0, o.1.schwerpunkt, &r), Umriss::neu(kanten, flaechen, u.0, u.1.schwerpunkt, &r))
        else { return ausgeklinkt(merkmale) };

    // Spitze eines Endes: Ebene n·x = n·C, größtes s = x·richtung über den Umriss dieser Stirnfläche.
    let spitze = |(n, f): &(V3, &Flaeche), um: &Umriss, richtung: V3| -> f64 {
        let t = quer(*n, a);
        let anteil = match einheit(t) {
            Some(e) => betrag(t) * um.stuetze(mal(e, -1.0), &r),
            None => 0.0,
        };
        (dot(*n, f.schwerpunkt) + anteil) / dot(*n, richtung)
    };
    let laenge = spitze(o, &uo, a) + spitze(u, &uu, mal(a, -1.0));
    let bearbeitet = flaechen.iter().any(|f| !matches!(f.form, Form::Ebene(_)) && !ist_laengs(f, a));
    let querschnitt_unklar = match querschnitt {
        Some(q) => [o, u].iter().any(|(n, f)| (f.inhalt * dot(*n, a).abs() - q).abs() > 1e-3 * q),
        None => true,
    };

    let bezug = uo.bezug(quer(o.1.schwerpunkt, a), &r, art);
    // `d` zeigt zwischen die Schenkel; langer Schenkel = Querrichtung mit der größeren Breite.
    let sinn = |um: &Umriss, d: V3, richtung: V3| -> i8 {
        if art != Art::Winkel {
            return 0;
        }
        let lang = um.strecken.iter().filter_map(|(x, y)| einheit(plus(*y, *x, -1.0)))
            .filter(|l| flaechen.iter().any(|f| matches!(f.form, Form::Ebene(m) if ist_laengs(f, a) && dot(m, *l).abs() > 0.9998)))
            .max_by(|x, y| um.breite(*x, &r).total_cmp(&um.breite(*y, &r)));
        let Some(l) = lang else { return 0 };
        let l = if dot(l, d) < 0.0 { mal(l, -1.0) } else { l };
        if (um.breite(l, &r) - um.breite(kreuz(a, l), &r)).abs() < 0.5 {
            return 0;
        }
        if dot(kreuz(l, d), richtung) > 0.0 { 1 } else { -1 }
    };
    let ende = |(n, stirn): &(V3, &Flaeche), um: &Umriss, richtung: V3| -> Ende {
        let winkel = betrag(kreuz(*n, a)).atan2(dot(*n, richtung)).to_degrees();
        match (bezug, einheit(quer(*n, a))) {
            (Some((g, takt)), Some(t)) if winkel > GERADE => {
                let zur_seite = flaechen.iter().any(|f| matches!(f.form, Form::Ebene(m) if ist_laengs(f, a) && dot(m, t).abs() > 0.9998));
                let (b, h) = (um.breite(t, &r), um.breite(kreuz(a, t), &r));
                // Die Spitze liegt gegen die Quer-Richtung der Außennormale.
                let ueber = um.ueberhang(mal(t, -1.0), quer(stirn.schwerpunkt, a), &r) / b;
                let spitze = match art {
                    Art::Winkel | Art::U if !zur_seite || ueber.abs() < 0.02 => None,
                    Art::Winkel => Some(if ueber > 0.0 { ("Spitze am Schenkelende", "tip at leg end") } else { ("Spitze an der Ferse", "tip at heel") }),
                    Art::U => Some(if ueber > 0.0 { ("Spitze an den Flanschenden", "tip at flange ends") } else { ("Spitze am Steg", "tip at web") }),
                    _ => None,
                };
                let seite = if !zur_seite { Seite::Eck }
                    else if art == Art::Winkel && (b - h).abs() < 0.5 { Seite::Egal }
                    else if takt < 100.0 { Seite::Egal }
                    else if (b - h).abs() < 0.5 { Seite::Unklar }
                    else { Seite::Breite(b) };
                Ende { winkel, phi: Some(drehwinkel(r.richtung(g), t, richtung)), takt, seite, spitze, sinn: sinn(um, r.richtung(g), richtung) }
            }
            _ => Ende { winkel, phi: None, takt: 360.0, seite: Seite::Egal, spitze: None, sinn: 0 },
        }
    };
    let enden = [ende(o, &uo, a), ende(u, &uu, mal(a, -1.0))];
    let versatz = if enden.iter().all(|e| e.winkel > GERADE) {
        // Beide Normalen auf dieselbe Achsrichtung gedreht: gleich = parallele Schnitte.
        match (einheit(quer(o.0, a)), einheit(quer(mal(u.0, -1.0), a))) {
            (Some(x), Some(y)) => Some(drehwinkel(y, x, a)),
            _ => None,
        }
    } else {
        None
    };
    Some(Mass { laenge: Some(laenge), schnitt: Schnitt::Gerade { enden, versatz, bearbeitet }, querschnitt_unklar, merkmale, spanne: max - min })
}

fn winkel_gleich(a: f64, b: f64, tol: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) <= tol
}

fn ende_gleich(a: &Ende, b: &Ende) -> bool {
    (a.winkel - b.winkel).abs() <= 0.05
        && a.sinn == b.sinn
        && match (a.phi, b.phi) {
            (Some(x), Some(y)) => a.takt == b.takt && winkel_gleich(x * 360.0 / a.takt, y * 360.0 / a.takt, 0.5 * 360.0 / a.takt),
            (None, None) => true,
            _ => false,
        }
}

/// Bearbeitete Teile: gleiche Flächen an gleicher Stelle längs, vorwärts oder umgedreht.
fn merkmale_gleich(a: &Mass, b: &Mass) -> bool {
    let passt = |lage: &dyn Fn(f64) -> f64| {
        let mut rest: Vec<(f64, f64)> = b.merkmale.iter().map(|(i, s)| (*i, lage(*s))).collect();
        a.merkmale.iter().all(|(i, s)| {
            rest.iter().position(|(j, t)| (i - j).abs() <= 1e-3 * i.max(1.0) && (s - t).abs() <= 0.05).map(|p| rest.swap_remove(p)).is_some()
        })
    };
    a.merkmale.len() == b.merkmale.len() && (passt(&|s| s) || passt(&|s| b.spanne - s))
}

/// Gibt es zu diesem Zuschnitt ein Spiegelteil, das sich durch Drehen und Wenden nicht deckt?
/// Längs gespiegelt tauschen die Enden, und jede Drehlage kehrt ihr Vorzeichen um.
pub fn haendig(m: &Mass) -> bool {
    let mut s = m.clone();
    if let Schnitt::Gerade { enden, versatz, .. } = &mut s.schnitt {
        for e in enden {
            e.phi = e.phi.map(|p| -p);
            e.sinn = -e.sinn;
        }
        *versatz = versatz.map(|v| -v);
    }
    !gleich(m, &s)
}

/// Gleiches Sägeteil? Vertauschte Enden zählen als gleich, Spiegelteile nicht.
pub fn gleich(a: &Mass, b: &Mass) -> bool {
    let laenge = match (a.laenge, b.laenge) {
        (Some(x), Some(y)) => (x - y).abs() <= 0.05,
        (None, None) => true,
        _ => false,
    };
    let sauber = |m: &Mass| !m.querschnitt_unklar && matches!(m.schnitt, Schnitt::Gerade { bearbeitet: false, .. });
    if !laenge || a.querschnitt_unklar != b.querschnitt_unklar || (!(sauber(a) && sauber(b)) && !merkmale_gleich(a, b)) {
        return false;
    }
    match (&a.schnitt, &b.schnitt) {
        (Schnitt::Ausgeklinkt, Schnitt::Ausgeklinkt) => true,
        (Schnitt::Gerade { enden: x, versatz: v, bearbeitet: p }, Schnitt::Gerade { enden: y, versatz: w, bearbeitet: q }) => {
            p == q
                && match (v, w) {
                    (Some(v), Some(w)) => winkel_gleich(*v, *w, 0.5),
                    (None, None) => true,
                    _ => false,
                }
                && ((ende_gleich(&x[0], &y[0]) && ende_gleich(&x[1], &y[1]))
                    || (ende_gleich(&x[0], &y[1]) && ende_gleich(&x[1], &y[0])))
        }
        _ => false,
    }
}

#[cfg(test)]
pub mod attrappe {
    //! Baut Kanten und Flächen gerader Profile mit zwei schrägen Schnitten für die Tests.
    use super::*;
    use serde_json::json;

    /// Prisma entlang z mit Vieleck-Querschnitt; Schnitte: z = h + p·x + q·y (oben) bzw. 0 + p·x + q·y (unten).
    pub fn prisma(ecken: &[[f64; 2]], h: f64, oben: [f64; 2], unten: [f64; 2]) -> (Value, Value) {
        let z = |e: [f64; 2], s: [f64; 2], h: f64| h + s[0] * e[0] + s[1] * e[1];
        let mut kanten = vec![];
        let mut flaechen = vec![];
        let mut kante = |a: V3, b: V3| {
            kanten.push(json!({"start": a, "end": b, "mid": mal(plus(a, b, 1.0), 0.5), "length": betrag(plus(b, a, -1.0))}));
        };
        let n = ecken.len();
        let (mut fl, mut sx, mut sy) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (a, b) = (ecken[i], ecken[(i + 1) % n]);
            let (au, ao) = ([a[0], a[1], z(a, unten, 0.0)], [a[0], a[1], z(a, oben, h)]);
            let (bu, bo) = ([b[0], b[1], z(b, unten, 0.0)], [b[0], b[1], z(b, oben, h)]);
            kante(au, ao);
            kante(au, bu);
            kante(ao, bo);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            flaechen.push(json!({"name": "F7:l1:face:1", "area": l * ((ao[2] - au[2]) + (bo[2] - bu[2])) / 2.0,
                "centroid": mal(plus(au, bo, 1.0), 0.5), "plane_normal": [d[1] / l, -d[0] / l, 0.0], "surface_type": "plane"}));
            let k = a[0] * b[1] - b[0] * a[1];
            fl += k / 2.0;
            sx += (a[0] + b[0]) * k / 6.0;
            sy += (a[1] + b[1]) * k / 6.0;
        }
        let m = [sx / fl, sy / fl];
        for (s, hh) in [(oben, h), (unten, 0.0)] {
            let nn = einheit([-s[0], -s[1], 1.0]).unwrap();
            flaechen.push(json!({"name": "F7:l1:face:9", "area": fl.abs() / nn[2], "centroid": [m[0], m[1], z(m, s, hh)],
                "plane_normal": nn, "surface_type": "plane"}));
        }
        (json!({"edges": kanten}), json!({"faces": flaechen}))
    }

    pub fn rechteck(b: f64, h: f64) -> Vec<[f64; 2]> {
        vec![[-b / 2.0, -h / 2.0], [b / 2.0, -h / 2.0], [b / 2.0, h / 2.0], [-b / 2.0, h / 2.0]]
    }

    pub fn winkelprofil() -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [50.0, 0.0], [50.0, 5.0], [5.0, 5.0], [5.0, 50.0], [0.0, 50.0]]
    }

    pub fn miss(p: &(Value, Value), q: Option<f64>) -> Mass {
        miss_art(p, q, Art::Andere)
    }
    pub fn miss_art(p: &(Value, Value), q: Option<f64>, art: Art) -> Mass {
        messe(&kanten(&p.0).unwrap(), &flaechen(&p.1).unwrap(), q, art).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::attrappe::*;
    use super::*;
    use serde_json::json;

    fn gerade(m: &Mass) -> ([Ende; 2], Option<f64>, bool) {
        match &m.schnitt {
            Schnitt::Gerade { enden, versatz, bearbeitet } => (*enden, *versatz, *bearbeitet),
            s => panic!("{s:?}"),
        }
    }

    #[test]
    fn gerade_geschnitten() {
        let m = miss(&prisma(&rechteck(40.0, 40.0), 500.0, [0.0, 0.0], [0.0, 0.0]), None);
        assert!((m.laenge.unwrap() - 500.0).abs() < 1e-9);
        let (e, v, b) = gerade(&m);
        assert!(e.iter().all(|e| e.winkel < 1e-6) && v.is_none() && !b);
    }

    #[test]
    fn gehrung_gegengleich_spitze_zu_spitze() {
        // 45° beidseits, außen länger: Spitze-Spitze = Mittellänge + 2·20.
        let m = miss(&prisma(&rechteck(40.0, 40.0), 500.0, [1.0, 0.0], [-1.0, 0.0]), None);
        assert!((m.laenge.unwrap() - 540.0).abs() < 1e-9, "{:?}", m.laenge);
        let (e, v, _) = gerade(&m);
        assert!(e.iter().all(|e| (e.winkel - 45.0).abs() < 1e-9));
        assert!((v.unwrap().abs() - 180.0).abs() < 1e-6, "{v:?}");
    }

    #[test]
    fn parallel_und_verdreht() {
        let p = miss(&prisma(&rechteck(40.0, 40.0), 500.0, [1.0, 0.0], [1.0, 0.0]), None);
        assert!((p.laenge.unwrap() - 540.0).abs() < 1e-9);
        assert!(gerade(&p).1.unwrap().abs() < 1e-6);
        let r = miss(&prisma(&rechteck(40.0, 40.0), 500.0, [0.0, 1.0], [1.0, 0.0]), None);
        let l = miss(&prisma(&rechteck(40.0, 40.0), 500.0, [0.0, -1.0], [1.0, 0.0]), None);
        let (vr, vl) = (gerade(&r).1.unwrap(), gerade(&l).1.unwrap());
        assert!((vr.abs() - 90.0).abs() < 1e-6 && (vr + vl).abs() < 1e-6, "{vr} {vl}");
        assert!(!gleich(&r, &l), "Spiegelteile sind verschiedene Sägeteile");
    }

    #[test]
    fn schnitt_ueber_eck_zaehlt_bis_zur_spitze() {
        // Neigung diagonal: Spitze liegt an der Ecke (20, 20).
        let m = miss(&prisma(&rechteck(40.0, 40.0), 500.0, [0.5, 0.5], [0.0, 0.0]), None);
        assert!((m.laenge.unwrap() - 520.0).abs() < 1e-9, "{:?}", m.laenge);
    }

    /// Rundrohr: nur Kreiskanten mit einem Punkt, die Spitze steckt im Zylinderradius.
    #[test]
    fn rundrohr_bis_zur_spitze() {
        let w = 45f64.to_radians();
        let n = [-w.sin(), 0.0, w.cos()];
        // Schnitt oben z = 300 + x, unten gerade; Naht bei y = 25 (dort ist z = 300).
        let k = json!({"edges": [
            {"start": [0.0, 25.0, 300.0], "end": [0.0, 25.0, 300.0], "mid": [0.0, -25.0, 300.0], "length": 191.0},
            {"start": [0.0, 25.0, 0.0], "end": [0.0, 25.0, 0.0], "mid": [0.0, -25.0, 0.0], "length": 157.0}]});
        let f = json!({"faces": [
            {"area": 47000.0, "centroid": [0.0, 0.0, 150.0], "surface_type": "cylinder", "plane_normal": null,
             "cylinder": {"axis": [0.0, 0.0, 1.0], "origin": [0.0, 0.0, 7.0], "radius": 25.0}},
            {"area": 400.0, "centroid": [0.0, 0.0, 300.0], "surface_type": "plane", "plane_normal": n},
            {"area": 300.0, "centroid": [0.0, 0.0, 0.0], "surface_type": "plane", "plane_normal": [0.0, 0.0, 1.0]}]});
        let m = miss(&(k, f), None);
        assert!((m.laenge.unwrap() - 325.0).abs() < 1e-9, "{:?}", m.laenge);
        assert!((gerade(&m).0[0].winkel - 45.0).abs() < 1e-9);
    }

    #[test]
    fn kurzes_flachstahlstueck_nimmt_den_querschnitt() {
        // 40 × 5, nur 30 lang: ohne Querschnitt wäre 40 die „Länge“.
        let p = prisma(&rechteck(40.0, 5.0), 30.0, [0.0, 0.0], [0.0, 0.0]);
        assert!((miss(&p, Some(200.0)).laenge.unwrap() - 30.0).abs() < 1e-9);
        assert!((miss(&p, None).laenge.unwrap() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn ausgeklinkt_wird_erkannt() {
        let (k, mut f) = prisma(&rechteck(40.0, 40.0), 500.0, [0.0, 0.0], [0.0, 0.0]);
        f["faces"].as_array_mut().unwrap().push(json!({"area": 100.0, "centroid": [0.0, 0.0, 480.0],
            "plane_normal": [0.0, 0.0, 1.0], "surface_type": "plane"}));
        assert!(matches!(miss(&(k, f), None).schnitt, Schnitt::Ausgeklinkt));
    }

    #[test]
    fn bohrung_gilt_als_bearbeitet() {
        let (k, mut f) = prisma(&rechteck(40.0, 40.0), 500.0, [0.0, 0.0], [0.0, 0.0]);
        f["faces"].as_array_mut().unwrap().push(json!({"area": 100.0, "centroid": [0.0, 0.0, 250.0], "plane_normal": null,
            "cylinder": {"axis": [1.0, 0.0, 0.0], "origin": [0.0, 0.0, 250.0], "radius": 5.0}, "surface_type": "cylinder"}));
        let m = miss(&(k, f), None);
        assert!(gerade(&m).2 && (m.laenge.unwrap() - 500.0).abs() < 1e-9);
    }

    #[test]
    fn winkelprofil_links_und_rechts_verschieden() {
        let e = winkelprofil();
        // Gehrung über den einen bzw. den anderen Schenkel: Spiegelteile.
        let a = miss(&prisma(&e, 500.0, [1.0, 0.0], [0.0, 0.0]), None);
        let b = miss(&prisma(&e, 500.0, [0.0, 1.0], [0.0, 0.0]), None);
        assert!((a.laenge.unwrap() - b.laenge.unwrap()).abs() < 1e-9);
        assert!(!gleich(&a, &b));
        // Dasselbe Teil umgedreht (Spiegelung an z und an der Winkelhalbierenden = Drehung) ist gleich.
        let c = miss(&prisma(&e, 500.0, [0.0, 0.0], [0.0, -1.0]), None);
        assert!(gleich(&a, &c), "{a:?} {c:?}");
        let d = miss(&prisma(&e, 500.0, [0.0, 0.0], [-1.0, 0.0]), None);
        assert!(!gleich(&a, &d) && gleich(&b, &d));
    }

    /// HEB mit h = b: Gehrung über den Flansch und über den Steg sind verschiedene Teile.
    #[test]
    fn heb_flansch_und_steg_verschieden() {
        let i = [[-50.0, -50.0], [50.0, -50.0], [50.0, -40.0], [3.0, -40.0], [3.0, 40.0], [50.0, 40.0],
                 [50.0, 50.0], [-50.0, 50.0], [-50.0, 40.0], [-3.0, 40.0], [-3.0, -40.0], [-50.0, -40.0]];
        let teil = |o: [f64; 2]| miss(&prisma(&i, 500.0, o, [0.0, 0.0]), None);
        let (steg, flansch) = (teil([0.0, 1.0]), teil([1.0, 0.0]));
        assert_eq!(steg.laenge, flansch.laenge);
        assert!(!gleich(&steg, &flansch));
        assert!(gleich(&steg, &teil([0.0, -1.0])) && gleich(&flansch, &teil([-1.0, 0.0])));
        assert_eq!(gerade(&steg).0.iter().find(|e| e.winkel > 1.0).unwrap().seite, Seite::Unklar);
    }

    #[test]
    fn schnittseite() {
        let seite = |e: &[[f64; 2]], o: [f64; 2]| gerade(&miss(&prisma(e, 500.0, o, [0.0, 0.0]), None)).0.iter().find(|e| e.winkel > 1.0).unwrap().seite;
        let Seite::Breite(b) = seite(&rechteck(60.0, 40.0), [1.0, 0.0]) else { panic!() };
        assert!((b - 60.0).abs() < 1e-9);
        let Seite::Breite(b) = seite(&rechteck(60.0, 40.0), [0.0, 1.0]) else { panic!() };
        assert!((b - 40.0).abs() < 1e-9);
        assert_eq!(seite(&rechteck(40.0, 40.0), [1.0, 0.0]), Seite::Egal);
        assert_eq!(seite(&rechteck(40.0, 40.0), [0.7, 0.7]), Seite::Eck);
        assert_eq!(seite(&winkelprofil(), [1.0, 0.0]), Seite::Unklar);
    }

    #[test]
    fn quadratrohr_viertelgedreht_ist_gleich() {
        let teil = |o: [f64; 2]| miss(&prisma(&rechteck(40.0, 40.0), 500.0, o, [0.0, 0.0]), None);
        assert!(gleich(&teil([1.0, 0.0]), &teil([0.0, 1.0])));
        assert!(!gleich(&teil([1.0, 0.0]), &teil([0.5f64.sqrt(), 0.5f64.sqrt()])), "flach und über Eck");
    }

    #[test]
    fn querschnitt_wird_gegen_das_soll_gehalten() {
        let p = prisma(&rechteck(40.0, 40.0), 500.0, [1.0, 0.0], [0.0, 0.0]);
        assert!(!miss(&p, Some(1600.0)).querschnitt_unklar);
        assert!(miss(&p, Some(1700.0)).querschnitt_unklar && miss(&p, None).querschnitt_unklar);
    }

    #[test]
    fn bohrung_an_anderer_stelle_ist_ein_anderes_teil() {
        let teil = |x: f64| {
            let (k, mut f) = prisma(&rechteck(40.0, 40.0), 500.0, [0.0, 0.0], [0.0, 0.0]);
            f["faces"].as_array_mut().unwrap().push(json!({"area": 100.0, "centroid": [0.0, 0.0, x], "plane_normal": null,
                "cylinder": {"axis": [1.0, 0.0, 0.0], "origin": [0.0, 0.0, x], "radius": 5.0}, "surface_type": "cylinder"}));
            miss(&(k, f), Some(1600.0))
        };
        assert!(!gleich(&teil(100.0), &teil(250.0)));
        assert!(gleich(&teil(100.0), &teil(100.0)) && gleich(&teil(100.0), &teil(400.0)), "umgedreht ist gleich");
    }

    /// U, dessen Umriss- und Flächenschwerpunkt fast zusammenfallen (wie UNP 260): Spiegelteile bleiben getrennt.
    #[test]
    fn u_profil_spiegelteile_und_spitze() {
        for b in [20.0, 30.0, 40.0, 55.0, 70.0, 90.0] {
            let u = [[0.0, -50.0], [b, -50.0], [b, -40.0], [6.0, -40.0], [6.0, 40.0], [b, 40.0], [b, 50.0], [0.0, 50.0]];
            let teil = |o: [f64; 2], v: [f64; 2]| miss_art(&prisma(&u, 500.0, o, v), None, Art::U);
            let (auf, ab) = (teil([0.0, 1.0], [0.0, 0.0]), teil([0.0, -1.0], [0.0, 0.0]));
            assert!(!gleich(&auf, &ab) && haendig(&auf), "{b}");
            let spitze = |m: &Mass| gerade(m).0.iter().find_map(|e| e.spitze);
            assert_eq!(spitze(&auf), None);
            let (x, y) = (teil([1.0, 0.0], [0.0, 0.0]), teil([-1.0, 0.0], [0.0, 0.0]));
            assert!(!gleich(&x, &y) && !haendig(&x), "{b}");
            let mut s = [spitze(&x).unwrap(), spitze(&y).unwrap()];
            s.sort();
            assert_eq!(s.map(|s| s.0), ["Spitze am Steg", "Spitze an den Flanschenden"]);
        }
    }

    #[test]
    fn haendig_nur_wo_es_ein_spiegelteil_gibt() {
        let r = |o: [f64; 2], u: [f64; 2]| haendig(&miss(&prisma(&rechteck(60.0, 40.0), 500.0, o, u), None));
        assert!(!r([0.0, 0.0], [0.0, 0.0]) && !r([1.0, 0.0], [0.0, 0.0]) && !r([1.0, 0.0], [1.0, 0.0]) && !r([1.0, 0.0], [-1.0, 0.0]));
        assert!(r([1.0, 0.0], [0.0, 1.0]), "verdreht");
        let w = |o: [f64; 2], u: [f64; 2]| haendig(&miss_art(&prisma(&winkelprofil(), 500.0, o, u), None, Art::Winkel));
        assert!(w([1.0, 0.0], [0.0, 0.0]), "eine Gehrung am Winkel gibt es links und rechts");
        assert!(!w([0.0, 0.0], [0.0, 0.0]));
        assert!(w([1.0, 0.0], [1.0, 0.0]) != w([1.0, 0.0], [-1.0, 0.0]), "nur gegengleich deckt sich mit dem Spiegelbild");
    }

    /// Scharfkantiger Winkel 100x50: Bezugsrichtung genau 45° zwischen den Schenkeln (Gegenprüfung 26.12.2026).
    #[test]
    fn ungleichschenkliger_winkel_laesst_sich_nicht_wenden() {
        let w = [[0.0, 0.0], [100.0, 0.0], [100.0, 8.0], [8.0, 8.0], [8.0, 50.0], [0.0, 50.0]];
        let teil = |o: [f64; 2], u: [f64; 2]| miss_art(&prisma(&w, 500.0, o, u), None, Art::Winkel);
        for (x, y) in [(0.5, 0.5), (-0.5, -0.5), (1.0, 0.0), (0.0, 1.0)] {
            let rechts = teil([x, y], [0.0, 0.0]);
            assert!(haendig(&rechts) && gleich(&rechts, &teil([x, y], [0.0, 0.0])));
            for s in [1.0, -1.0] {
                assert!(!gleich(&rechts, &teil([0.0, 0.0], [s * x, s * y])), "{x} {y} {s}");
                assert!(!gleich(&rechts, &teil([0.0, 0.0], [s * y, s * x])), "{x} {y} {s} getauscht");
            }
        }
        assert!(gleich(&teil([0.0, 0.0], [0.0, 0.0]), &teil([0.0, 0.0], [0.0, 0.0])) && !haendig(&teil([0.0, 0.0], [0.0, 0.0])));
    }
}
