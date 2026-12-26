//! Positionsnummern: welche Ansicht, welche Rohrkante, wohin auf dem Blatt. Reine Rechnung ohne SolidCraft-Aufrufe.
use crate::mass::{betrag, dot, einheit, kreuz, plus, Kante, V3};
use serde_json::Value;

type P2 = [f64; 2];

/// Höhe des Kreiszeichens als Vielfaches der Tabellenschrift; die Ziffer darin wirkt dann etwa gleich groß.
pub const KREIS: f64 = 2.4;
/// Waagrechtes Stück der Bezugslinie samt Abstand zum Text, fest von SolidCraft (gemessen 0.71.0: 5 + 1 mm).
const ABSATZ: f64 = 6.0;

/// Ein Körper mit seinen Längskanten (Nummer in `model.edges`, Kante).
#[derive(Clone, Debug)]
pub struct Teil {
    pub name: String,
    achse: V3,
    kanten: Vec<(usize, Kante)>,
    /// Strecken längs, die den Umriss aufspannen (Anfang, Ende).
    mantel: Vec<[V3; 2]>,
}

impl Teil {
    /// `achse`: Rohrachse; None bei anderen Körpern, dann gilt die längste gerade Kante.
    pub fn neu(name: &str, kanten: &[Kante], achse: Option<V3>) -> Option<Teil> {
        let gerade = |k: &&(usize, Kante)| (betrag(plus(k.1.ende, k.1.start, -1.0)) - k.1.laenge).abs() < 1e-6 * k.1.laenge.max(1.0);
        let alle: Vec<(usize, Kante)> = kanten.iter().cloned().enumerate().collect();
        let gerade: Vec<&(usize, Kante)> = alle.iter().filter(gerade).collect();
        let richtung = |k: &Kante| einheit(plus(k.ende, k.start, -1.0));
        let achse = match achse {
            Some(a) => a,
            None => richtung(&gerade.iter().max_by(|a, b| a.1.laenge.total_cmp(&b.1.laenge))?.1)?,
        };
        let laengs: Vec<_> = gerade.into_iter().filter(|k| richtung(&k.1).is_some_and(|r| dot(r, achse).abs() > 1.0 - 1e-6)).cloned().collect();
        let max = laengs.iter().map(|k| k.1.laenge).fold(0.0, f64::max);
        // Kurze Stücke (Ausklinkung, Bohrungsrand) taugen nicht als Ziel für den Pfeil. Ein Rundrohr mit
        // geraden Schnitten hat keine Längskante, dann bleiben alle Kanten.
        let laengs: Vec<_> = laengs.into_iter().filter(|k| k.1.laenge >= 0.5 * max).collect();
        let kanten = if laengs.is_empty() { alle.clone() } else { laengs };
        let mantel = rundmantel(&kanten, &alle, achse).unwrap_or_else(|| kanten.iter().map(|k| [k.1.start, k.1.ende]).collect());
        (!kanten.is_empty()).then(|| Teil { name: name.into(), achse, kanten, mantel })
    }
    fn mitte(&self) -> V3 {
        let n = self.kanten.len() as f64;
        self.kanten.iter().fold([0.0; 3], |s, k| plus(s, k.1.mitte, 1.0 / n))
    }
}

type Koerper = (String, Value, bool);

/// „Rohr (3) (Rohr (3):2)“ (zweites Exemplar einer Komponente) → „Rohr (3)“; sonst None.
pub fn ohne_exemplar(name: &str) -> Option<&str> {
    let mut tiefe = 0;
    for (i, c) in name.char_indices().rev() {
        match c {
            ')' => tiefe += 1,
            '(' => tiefe -= 1,
            _ => {}
        }
        if tiefe == 0 {
            let (vorn, zahl) = (name[..i].strip_suffix(' ')?, name[i..].strip_suffix(')')?.rsplit_once(':')?.1);
            return (!vorn.is_empty() && !zahl.is_empty() && zahl.bytes().all(|b| b.is_ascii_digit())).then_some(vorn);
        }
    }
    None
}

/// Rundrohr: Es hat höchstens Nahtkanten (außen, innen), der Umriss kommt aus den Stirnkreisen. Sonst None.
fn rundmantel(laengs: &[(usize, Kante)], alle: &[(usize, Kante)], achse: V3) -> Option<Vec<[V3; 2]>> {
    if laengs.iter().filter(|k| betrag(plus(k.1.ende, k.1.start, -1.0)) > 1e-6).count() > 2 {
        return None;
    }
    // Geschlossene Kante: Mitte gegenüber dem Anfang. Schräg geschnitten zählt nur der Anteil quer zur Achse.
    let kreise: Vec<(V3, V3)> = alle.iter().filter(|k| betrag(plus(k.1.ende, k.1.start, -1.0)) < 1e-6 && k.1.laenge > 1e-6).map(|k| {
        let d = plus(k.1.mitte, k.1.start, -1.0);
        (plus(k.1.start, d, 0.5), plus(d, achse, -dot(d, achse)))
    }).collect();
    let quer = kreise.iter().map(|k| k.1).max_by(|a, b| betrag(*a).total_cmp(&betrag(*b)))?;
    let r = betrag(quer) / 2.0;
    let mitten = || kreise.iter().filter(|k| betrag(k.1) > 1.98 * r).map(|k| k.0);
    let (a, b) = (mitten().min_by(|a, b| dot(*a, achse).total_cmp(&dot(*b, achse)))?, mitten().max_by(|a, b| dot(*a, achse).total_cmp(&dot(*b, achse)))?);
    let e1 = einheit(quer)?;
    let e2 = kreuz(achse, e1);
    Some((0..16).map(|i| {
        let (s, c) = (i as f64 * std::f64::consts::PI / 8.0).sin_cos();
        [a, b].map(|m| plus(plus(m, e1, r * c), e2, r * s))
    }).collect())
}

/// Ansicht auf dem Blatt (aus `drawing.view.inspect`).
#[derive(Clone, Debug)]
pub struct Ansicht {
    pub id: String,
    pub name: String,
    blick: V3,
    x: V3,
    y: V3,
    /// Mitte der Ansicht auf dem Blatt und in Modellmaßen auf der Ansichtsebene.
    pub mitte: P2,
    modellmitte: P2,
    massstab: f64,
    /// Umriss auf dem Blatt: links, unten, rechts, oben.
    pub rand: [f64; 4],
    /// Alle Körper: (Name, Pfad der Komponenten, hier gezeichnet).
    koerper: Vec<Koerper>,
}

fn zahlen<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let a = v.as_array().filter(|a| a.len() == N)?;
    let mut z = [0.0; N];
    for (z, v) in z.iter_mut().zip(a) {
        *z = v.as_f64()?;
    }
    Some(z)
}

/// Umriss einer beliebigen Ansicht auf dem Blatt: links, unten, rechts, oben.
pub fn rand(v: &Value) -> Option<[f64; 4]> {
    let (min, max): (P2, P2) = (zahlen(&v["boundary_mm"]["min"])?, zahlen(&v["boundary_mm"]["max"])?);
    Some([min[0], min[1], max[0], max[1]])
}

impl Ansicht {
    /// None, wenn sich in der Ansicht nichts verlässlich beschriften lässt: Abwicklung, Schnitt, Detail,
    /// Explosion, andere Stellung oder Konfiguration.
    pub fn lies(v: &Value, name: &str) -> Option<Ansicht> {
        let s = &v["settings"];
        let normal = !["flat", "section", "detail"].contains(&v["kind"].as_str()?)
            && s["exploded"]["value"] == "assembled" && s["pose"]["value"] == "designed" && s["configuration"]["value"] == "active"
            && v["extents"]["status"] != "placeholder";
        if !normal {
            return None;
        }
        let r = &v["direction"];
        let (blick, x0, y0): (V3, V3, V3) = (einheit(zahlen(&r["direction"])?)?, zahlen(&r["x"])?, zahlen(&r["y"])?);
        // Die Achsen kommen ohne die Drehung der Ansicht, die Ausdehnung mit ihr (gemessen 0.71.0).
        let (sin, cos) = v["rotation"].as_f64().unwrap_or(0.0).to_radians().sin_cos();
        let kombi = |a: f64, b: f64| plus([a * x0[0], a * x0[1], a * x0[2]], y0, b);
        let (min, max): (P2, P2) = (zahlen(&v["boundary_mm"]["min"])?, zahlen(&v["boundary_mm"]["max"])?);
        let (emin, emax): (P2, P2) = (zahlen(&v["extents"]["min"])?, zahlen(&v["extents"]["max"])?);
        let gross = if emax[0] - emin[0] > emax[1] - emin[1] { 0 } else { 1 };
        let massstab = (max[gross] - min[gross]) / (emax[gross] - emin[gross]);
        if !massstab.is_finite() || massstab <= 0.0 {
            return None;
        }
        let koerper = v["bodies"].as_array()?.iter()
            .filter_map(|b| Some((b["body"].as_str()?.to_string(), b["path"].clone(), b["drawn"] == true))).collect();
        Some(Ansicht {
            id: v["view"].as_str()?.into(), name: name.into(), blick, x: kombi(cos, -sin), y: kombi(sin, cos),
            mitte: [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0],
            modellmitte: [(emin[0] + emax[0]) / 2.0, (emin[1] + emax[1]) / 2.0],
            massstab, rand: [min[0], min[1], max[0], max[1]], koerper,
        })
    }

    /// Raumbild: Der Blick liegt schräg zu allen drei Achsen.
    pub fn raumbild(&self) -> bool {
        self.blick.iter().all(|c| c.abs() > 0.1)
    }

    fn aufs_blatt(&self, p: V3) -> P2 {
        [self.mitte[0] + (dot(p, self.x) - self.modellmitte[0]) * self.massstab, self.mitte[1] + (dot(p, self.y) - self.modellmitte[1]) * self.massstab]
    }

    /// Ordnet jedem Teil seinen Körper der Ansicht zu; None = hier nicht gezeichnet.
    fn zuordnung(&self, teile: &[(usize, &Teil)]) -> Vec<Option<Koerper>> {
        let mut frei: Vec<Option<&Koerper>> = self.koerper.iter().map(Some).collect();
        let mut nimm = |name: &str| frei.iter_mut().find(|k| k.is_some_and(|k| k.0 == name)).and_then(|k| k.take()).cloned();
        let mut z: Vec<_> = teile.iter().map(|t| nimm(&t.1.name)).collect();
        // Weitere Exemplare einer Komponente heißen „Rohr (Holm:2)“, in der Ansicht aber nur „Rohr“.
        for (z, t) in z.iter_mut().zip(teile) {
            if let (None, Some(kurz)) = (&z, ohne_exemplar(&t.1.name)) {
                *z = nimm(kurz);
            }
        }
        // Erst jetzt aussortieren: Ein verstecktes Exemplar darf sich nicht den Platz eines sichtbaren nehmen.
        z.into_iter().map(|z| z.filter(|k| k.2)).collect()
    }

    fn bild(&self, t: &Teil) -> Bild {
        let (ax, ay) = (dot(t.achse, self.x), dot(t.achse, self.y));
        let l = ax.hypot(ay);
        let achse = (l > 0.05).then(|| [ax / l, ay / l]);
        let punkt = |p: V3| {
            let q = self.aufs_blatt(p);
            (q, achse.map_or(0.0, |a| q[0] * a[0] + q[1] * a[1]), -dot(p, self.blick))
        };
        let enden: Vec<_> = t.mantel.iter().map(|m| m.map(punkt)).collect();
        Bild { achse, huelle: huelle(enden.iter().flatten().map(|e| e.0).collect()), kanten: enden.iter().map(|[a, b]| [(a.1, a.2), (b.1, b.2)]).collect() }
    }

    /// Je Teil die Kante, auf die der Pfeil zeigen kann, ohne dass dort ein anderer Körper davorliegt.
    fn ziele(&self, teile: &[(usize, &Teil)]) -> Vec<Option<Ziel>> {
        let zuordnung = self.zuordnung(teile);
        let bilder: Vec<Option<Bild>> = teile.iter().zip(&zuordnung).map(|(t, z)| z.as_ref().map(|_| self.bild(t.1))).collect();
        let mitten: Vec<P2> = teile.iter().zip(&zuordnung).filter(|(_, z)| z.is_some()).map(|(t, _)| self.aufs_blatt(t.1.mitte())).collect();
        let n = mitten.len().max(1) as f64;
        let zentrum = mitten.iter().fold([0.0; 2], |s, m| [s[0] + m[0] / n, s[1] + m[1] / n]);
        teile.iter().zip(zuordnung).enumerate().map(|(i, ((_, teil), z))| {
            let (koerper, pfad, _) = z?;
            let ich = bilder[i].as_ref()?;
            let m = self.aufs_blatt(teil.mitte());
            // Nach außen: quer zum Rohr, weg von der Mitte des Rahmens.
            let weg = [m[0] - zentrum[0], m[1] - zentrum[1]];
            let w = weg[0].hypot(weg[1]);
            let mut u = match ich.achse {
                Some(a) => [-a[1], a[0]],
                None if w > 1e-6 => [weg[0] / w, weg[1] / w],
                None => [0.0, 1.0],
            };
            let s = u[0] * weg[0] + u[1] * weg[1];
            // Rohr durch die Mitte: nach oben, sonst nach rechts.
            if s < -1e-6 || (s.abs() <= 1e-6 && (u[1] < -1e-6 || (u[1].abs() <= 1e-6 && u[0] < 0.0))) {
                u = [-u[0], -u[1]];
            }
            // Zielkante: vorn (zum Betrachter) und außen.
            let guete = |k: &Kante| u[0] * dot(k.mitte, self.x) + u[1] * dot(k.mitte, self.y) - dot(k.mitte, self.blick);
            let mut kanten: Vec<&(usize, Kante)> = teil.kanten.iter().collect();
            kanten.sort_by(|p, q| guete(&q.1).total_cmp(&guete(&p.1)));
            // Wie weit steht dort ein anderer Körper vor diesem? Unter −1 mm: klar dahinter, keiner im Weg.
            let davor = |p: P2| -> f64 {
                let meine = ich.tiefe(p);
                bilder.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, b)| b.as_ref()).filter(|b| b.deckt(p))
                    .map(|b| b.tiefe(p) - meine).fold(f64::MIN, f64::max)
            };
            let werte: Vec<(f64, &(usize, Kante))> = kanten.into_iter().map(|k| (davor(self.aufs_blatt(k.1.mitte)), k)).collect();
            // Lieber eine Kante, an der kein anderer Körper bündig anliegt; notfalls eine solche. Von der Stirn
            // gesehen nicht: Auf einer Gehrungsecke gehört die sichtbare Fläche dem anderen Rohr.
            let k = werte.iter().find(|w| w.0 < -1.0).or_else(|| werte.iter().find(|w| w.0 <= 1.0 && ich.achse.is_some()))?.1;
            Some(Ziel { kante: k.0, spitze: self.aufs_blatt(k.1.mitte), aussen: u, voll: dot(teil.achse, self.blick).abs() < 0.02, koerper, pfad })
        }).collect()
    }
}

struct Ziel {
    kante: usize,
    spitze: P2,
    aussen: P2,
    /// Das Teil liegt in voller Länge da.
    voll: bool,
    koerper: String,
    pfad: Value,
}

/// Umriss eines Körpers auf dem Blatt samt Tiefe (größer = näher am Betrachter) längs seiner Achse.
struct Bild {
    /// Rohrachse auf dem Blatt; None, wenn man auf die Stirn schaut.
    achse: Option<P2>,
    huelle: Vec<P2>,
    kanten: Vec<[(f64, f64); 2]>,
}

impl Bild {
    /// Vorderste Tiefe des Körpers an der Stelle p.
    fn tiefe(&self, p: P2) -> f64 {
        let s = self.achse.map(|a| p[0] * a[0] + p[1] * a[1]);
        self.kanten.iter().map(|[a, b]| match s {
            Some(s) if (b.0 - a.0).abs() > 1e-9 => a.1 + ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) * (b.1 - a.1),
            _ => a.1.max(b.1),
        }).fold(f64::MIN, f64::max)
    }
    /// Liegt p im Umriss oder höchstens 0,3 mm daneben?
    fn deckt(&self, p: P2) -> bool {
        let n = self.huelle.len();
        let seiten = || (0..n).map(|i| [self.huelle[i], self.huelle[(i + 1) % n]]);
        seiten().any(|s| abstand_strecke(p, s) <= 0.3) || (n > 2 && seiten().all(|[a, b]| links(a, b, p) >= 0.0))
    }
}

/// > 0, wenn c links der Richtung a → b liegt.
fn links(a: P2, b: P2, c: P2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Konvexe Hülle gegen den Uhrzeigersinn.
fn huelle(mut p: Vec<P2>) -> Vec<P2> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| abstand(*a, *b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let halb = |punkte: &mut dyn Iterator<Item = P2>| {
        let mut h: Vec<P2> = Vec::new();
        for q in punkte {
            while h.len() > 1 && links(h[h.len() - 2], h[h.len() - 1], q) <= 1e-12 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut h = halb(&mut p.iter().copied());
    h.extend(halb(&mut p.iter().rev().copied()));
    h
}

/// Ansicht, in der die meisten noch offenen Teile zu beschriften sind, zuerst nach voller Länge gezählt;
/// bei Gleichstand die erste. None, wenn in keiner Ansicht eines zu sehen ist.
pub fn beste<'a>(ansichten: &'a [Ansicht], teile: &[(usize, &Teil)], offen: &[bool]) -> Option<&'a Ansicht> {
    let mut b: Option<((usize, usize), &Ansicht)> = None;
    for a in ansichten {
        let z: Vec<bool> = a.ziele(teile).iter().zip(offen).filter(|(_, o)| **o).filter_map(|(z, _)| z.as_ref().map(|z| z.voll)).collect();
        let n = (z.iter().filter(|v| **v).count(), z.len());
        if n.1 > 0 && b.is_none_or(|(m, _)| n > m) {
            b = Some((n, a));
        }
    }
    b.map(|b| b.1)
}

fn abstand(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn abstand_strecke(p: P2, [a, b]: [P2; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    abstand(p, [a[0] + t * d[0], a[1] + t * d[1]])
}

/// Kreiszeichen ① bis ㊿ (SolidCraft zeichnet alle, gemessen 0.71.0); darüber die blanke Zahl.
pub fn zeichen(n: usize) -> String {
    let c = match n {
        1..=20 => 0x2460 + n - 1,
        21..=35 => 0x3251 + n - 21,
        36..=50 => 0x32B1 + n - 36,
        _ => return n.to_string(),
    };
    char::from_u32(c as u32).map(String::from).unwrap_or_default()
}

/// Eine fertige Nummer: Kante als Anker, Platz relativ zur Ansichtsmitte.
#[derive(Debug)]
pub struct Nummer {
    /// Stelle in der Teileliste.
    pub teil: usize,
    pub pos: usize,
    pub koerper: String,
    pub pfad: Value,
    pub kante: usize,
    pub at: P2,
    pub rechts: bool,
    /// Mitte des Kreises auf dem Blatt.
    pub kreis: P2,
}

/// Setzt je offenem Teil (Position, Teil) eine Nummer; in dieser Ansicht Verdecktes bleibt aus. `sperren` sind belegte Rechtecke auf dem Blatt
/// (Tabelle, Schriftfeld, andere Ansichten), `feld` der nutzbare Bereich.
pub fn setze(a: &Ansicht, teile: &[(usize, &Teil)], offen: &[bool], hoehe: f64, feld: [f64; 4], sperren: &[[f64; 4]]) -> Vec<Nummer> {
    let halb = 0.7 * hoehe;
    let strecken: Vec<[P2; 2]> = teile.iter().zip(a.zuordnung(teile)).filter(|(_, z)| z.is_some())
        .flat_map(|(t, _)| t.1.kanten.iter().map(|k| [a.aufs_blatt(k.1.start), a.aufs_blatt(k.1.ende)])).collect();
    let mut fertig: Vec<Nummer> = Vec::new();
    for (i, z) in a.ziele(teile).into_iter().enumerate() {
        let Some(Ziel { kante, spitze, aussen: u, koerper, pfad, .. }) = z.filter(|_| offen[i]) else { continue };
        let stoss = |c: P2, r: &[f64; 4]| c[0] + halb > r[0] && c[0] - halb < r[2] && c[1] + halb > r[1] && c[1] - halb < r[3];
        let maengel = |c: P2| -> usize {
            // Aufs Blatt gehört die Nummer vor allem; Überdeckung zählt der Reihe nach weniger.
            let aussen = c[0] - halb < feld[0] || c[1] - halb < feld[1] || c[0] + halb > feld[2] || c[1] + halb > feld[3];
            1000 * aussen as usize
                + 100 * fertig.iter().filter(|f| abstand(f.kreis, c) < 2.0 * halb + 0.5).count()
                + 10 * sperren.iter().filter(|r| stoss(c, r)).count()
                + strecken.iter().any(|s| abstand_strecke(c, *s) < halb + 0.5) as usize
        };
        let g = hoehe / 6.0;
        let plaetze = [14.0, 18.0, 24.0, 32.0, 42.0].iter().flat_map(|d| [0.0f64, 25.0, -25.0, 50.0, -50.0, 75.0, -75.0].map(|w| (d * g, w.to_radians())))
            .map(|(d, w)| [d * (u[0] * w.cos() - u[1] * w.sin()), d * (u[0] * w.sin() + u[1] * w.cos())])
            // Die Bezugslinie endet waagrecht am Kreis, dafür braucht es seitlich Platz.
            .filter(|v| v[0].abs() >= halb + ABSATZ + 3.0 * g)
            .map(|v| [spitze[0] + v[0], spitze[1] + v[1]]);
        let Some(c) = plaetze.min_by_key(|c| maengel(*c)) else { continue };
        let rechts = c[0] > spitze[0];
        let x = if rechts { c[0] - halb } else { c[0] + halb };
        fertig.push(Nummer { teil: i, pos: teile[i].0, koerper, pfad, kante, at: [x - a.mitte[0], c[1] - a.mitte[1]], rechts, kreis: c });
    }
    fertig
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// Ansicht 1:10, Mitte des Blattes bei (200, 150), Ausdehnung ±1000 mm um den Ursprung.
    pub fn ansicht(id: &str, blick: V3, x: V3, drehung: f64, koerper: &[&str]) -> Value {
        json!({"view": id, "kind": "base", "rotation": drehung,
            "direction": {"direction": blick, "x": x, "y": kreuz(x, blick)},
            "boundary_mm": {"min": [100.0, 50.0], "max": [300.0, 250.0]},
            "extents": {"min": [-1000.0, -1000.0], "max": [1000.0, 1000.0], "status": "approximate"},
            "settings": {"exploded": {"value": "assembled"}, "pose": {"value": "designed"}, "configuration": {"value": "active"}},
            "bodies": koerper.iter().map(|k| json!({"body": k, "path": [], "drawn": true})).collect::<Vec<_>>()})
    }
    /// Quadratrohr 40 von a nach b in der Ebene z = 0.
    fn rohr(name: &str, a: P2, b: P2) -> Teil {
        let l = abstand(a, b);
        let q = [-(b[1] - a[1]) / l * 20.0, (b[0] - a[0]) / l * 20.0];
        let k: Vec<Kante> = [(1.0, 20.0), (1.0, -20.0), (-1.0, 20.0), (-1.0, -20.0)].iter().map(|(s, z)| {
            let (p, r) = ([a[0] + s * q[0], a[1] + s * q[1], *z], [b[0] + s * q[0], b[1] + s * q[1], *z]);
            Kante { start: p, mitte: [(p[0] + r[0]) / 2.0, (p[1] + r[1]) / 2.0, *z], ende: r, laenge: l }
        }).collect();
        Teil::neu(name, &k, einheit([b[0] - a[0], b[1] - a[1], 0.0])).unwrap()
    }
    fn rahmen() -> Vec<Teil> {
        vec![rohr("oben", [-400.0, 600.0], [400.0, 600.0]), rohr("links", [-400.0, -600.0], [-400.0, 600.0]),
             rohr("rechts", [400.0, -600.0], [400.0, 600.0]), rohr("quer", [-400.0, -300.0], [400.0, -300.0])]
    }
    const NAMEN: [&str; 4] = ["oben", "links", "rechts", "quer"];
    fn oben(drehung: f64) -> Ansicht {
        Ansicht::lies(&ansicht("oben", [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], drehung, &NAMEN), "Oben").unwrap()
    }
    fn vorn() -> Ansicht {
        Ansicht::lies(&ansicht("vorn", [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.0, &NAMEN), "Vorn").unwrap()
    }
    const FELD: [f64; 4] = [10.0, 10.0, 410.0, 287.0];

    #[test]
    fn ansicht_mit_den_meisten_vollen_rohren() {
        let r = rahmen();
        let t: Vec<_> = r.iter().enumerate().collect();
        let zahl = |a: &Ansicht| a.ziele(&t).iter().flatten().count();
        // Von vorn verdeckt „quer“ das obere Rohr und liegt vor den Stirnseiten.
        assert_eq!((zahl(&vorn()), zahl(&oben(0.0))), (3, 4));
        let a = [vorn(), oben(0.0)];
        assert_eq!(beste(&a, &t, &[true; 4]).unwrap().id, "oben");
        assert!(beste(&[], &t, &[true; 4]).is_none() && beste(&a, &t, &[false; 4]).is_none());
    }

    /// Rohr mit beliebiger Achse; q1, q2 spannen den Querschnitt auf.
    fn stab(name: &str, a: V3, b: V3, q1: V3, q2: V3) -> Teil {
        let l = betrag(plus(b, a, -1.0));
        let k: Vec<Kante> = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().map(|(s, r)| {
            let v = |p: V3| plus(plus(p, q1, 20.0 * s), q2, 20.0 * r);
            let (p, q) = (v(a), v(b));
            Kante { start: p, mitte: plus([p[0] / 2.0, p[1] / 2.0, p[2] / 2.0], q, 0.5), ende: q, laenge: l }
        }).collect();
        Teil::neu(name, &k, einheit(plus(b, a, -1.0))).unwrap()
    }

    #[test]
    fn verdeckte_rohre_kommen_in_die_naechste_ansicht() {
        // Tischgestell: Rahmen oben, vier Beine bündig darunter.
        let mut r = rahmen();
        let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        for (i, (a, b)) in [(-400.0, -560.0), (400.0, -560.0), (-400.0, 560.0), (400.0, 560.0)].iter().enumerate() {
            r.push(stab(["b1", "b2", "b3", "b4"][i], [*a, *b, -720.0], [*a, *b, -20.0], x, y));
        }
        let t: Vec<_> = r.iter().enumerate().collect();
        let namen = [&NAMEN[..], &["b1", "b2", "b3", "b4"]].concat();
        let lies = |id: &str, blick, x| Ansicht::lies(&ansicht(id, blick, x, 0.0, &namen), id).unwrap();
        let (o, v) = (lies("oben", [0.0, 0.0, -1.0], x), lies("vorn", y, x));
        let sieht = |a: &Ansicht| a.ziele(&t).iter().map(|z| z.is_some()).collect::<Vec<_>>();
        assert_eq!(sieht(&o), [true, true, true, true, false, false, false, false], "Beine unter dem Rahmen");
        let s = sieht(&v);
        assert!(s[4] && s[5] && !s[6] && !s[7], "vordere Beine verdecken die hinteren: {s:?}");
        let a = [o, v];
        assert_eq!(beste(&a, &t, &[true; 8]).unwrap().id, "oben");
        let offen = [false, false, false, false, true, true, true, true];
        assert_eq!(beste(&a, &t, &offen).unwrap().id, "vorn");
        let n = setze(&a[1], &t, &offen, 6.0, FELD, &[]);
        assert_eq!(n.iter().map(|n| (n.teil, n.koerper.as_str())).collect::<Vec<_>>(), [(4, "b1"), (5, "b2")]);
    }

    #[test]
    fn nummern_aussen_vorn_und_ohne_ueberdeckung() {
        let r = rahmen();
        let t: Vec<_> = r.iter().enumerate().collect();
        for drehung in [0.0, 30.0, 90.0] {
            let a = oben(drehung);
            let tabelle = [15.0, 15.0, 190.0, 45.0];
            let n = setze(&a, &t, &[true; 4], 6.0, FELD, &[tabelle]);
            assert_eq!(n.iter().map(|n| n.pos).collect::<Vec<_>>(), [0, 1, 2, 3]);
            for (i, x) in n.iter().enumerate() {
                let (_, k) = &r[i].kanten.iter().find(|k| k.0 == x.kante).unwrap();
                assert_eq!(k.mitte[2], 20.0, "Kante auf der Seite des Betrachters");
                let spitze = a.aufs_blatt(k.mitte);
                assert!((x.kreis[0] - spitze[0]).abs() >= 4.2 + ABSATZ && abstand(x.kreis, spitze) < 45.0);
                assert_eq!(x.rechts, x.kreis[0] > spitze[0]);
                assert!(n[..i].iter().all(|y| abstand(x.kreis, y.kreis) > 8.4));
                for d in &r {
                    for k in &d.kanten {
                        assert!(abstand_strecke(x.kreis, [a.aufs_blatt(k.1.start), a.aufs_blatt(k.1.ende)]) > 4.2, "{drehung}: {x:?} auf {}", d.name);
                    }
                }
            }
        }
        // Ungedreht: links liegt die Nummer links vom Rohr, rechts rechts davon.
        let n = setze(&oben(0.0), &t, &[true; 4], 6.0, FELD, &[]);
        assert!(n[1].kreis[0] < 158.0 && n[2].kreis[0] > 242.0 && n[0].kreis[1] > 212.0);
    }

    #[test]
    fn gehrungsecke_von_der_stirn_bekommt_keine_nummer() {
        let (x, z) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let seite = |tiefe: f64| stab("seite", [380.0, tiefe, 0.0], [380.0, 900.0, 0.0], x, z);
        for (tiefe, soll) in [(-20.0, false), (-60.0, true)] {
            // Bündig mit dem Querrohr davor bzw. 40 mm vorstehend.
            let r = [stab("quer", [-400.0, 0.0, 0.0], [400.0, 0.0, 0.0], [0.0, 1.0, 0.0], z), seite(tiefe)];
            let t: Vec<_> = r.iter().enumerate().collect();
            let a = Ansicht::lies(&ansicht("a", [0.0, 1.0, 0.0], x, 0.0, &["quer", "seite"]), "").unwrap();
            assert_eq!(a.ziele(&t)[1].is_some(), soll, "{tiefe}");
        }
    }

    #[test]
    fn rundrohr_verdeckt_mit_seinem_mantel() {
        // Rohr 60 längs x mit Naht oben, darunter ein Rohr 30 längs x: von oben verdeckt, von unten frei.
        let rund = |name: &str, r: f64, z: f64| {
            let kreis = |x: f64| Kante { start: [x, 0.0, z + r], mitte: [x, 0.0, z - r], ende: [x, 0.0, z + r], laenge: 2.0 * std::f64::consts::PI * r };
            let naht = Kante { start: [-300.0, 0.0, z + r], mitte: [0.0, 0.0, z + r], ende: [300.0, 0.0, z + r], laenge: 600.0 };
            Teil::neu(name, &[kreis(-300.0), naht, kreis(300.0)], Some([1.0, 0.0, 0.0])).unwrap()
        };
        let r = [rund("dick", 30.0, 0.0), rund("dünn", 15.0, -60.0)];
        let t: Vec<_> = r.iter().enumerate().collect();
        let sieht = |blick: V3, x: V3| Ansicht::lies(&ansicht("a", blick, x, 0.0, &["dick", "dünn"]), "").unwrap().ziele(&t).iter().map(|z| z.is_some()).collect::<Vec<_>>();
        assert_eq!(sieht([0.0, 0.0, -1.0], [1.0, 0.0, 0.0]), [true, false]);
        assert_eq!(sieht([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), [true, true]);
    }

    #[test]
    fn drehung_dreht_gegen_den_uhrzeigersinn() {
        let p = oben(90.0).aufs_blatt([500.0, 0.0, 0.0]);
        assert!(abstand(p, [200.0, 200.0]) < 1e-9, "{p:?}");
    }

    #[test]
    fn nur_brauchbare_ansichten() {
        let gut = ansicht("a", [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.0, &NAMEN);
        assert!(Ansicht::lies(&gut, "").is_some_and(|a| !a.raumbild()));
        for (pfad, wert) in [("/kind", json!("section")), ("/kind", json!("flat")), ("/settings/exploded/value", json!({"view": 1})), ("/extents/status", json!("placeholder"))] {
            let mut v = gut.clone();
            *v.pointer_mut(pfad).unwrap() = wert;
            assert!(Ansicht::lies(&v, "").is_none(), "{pfad}");
        }
        let iso = ansicht("i", [-1.0, 1.0, -1.0], [std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2, 0.0], 0.0, &NAMEN);
        assert!(Ansicht::lies(&iso, "").unwrap().raumbild());
    }

    #[test]
    fn exemplare_von_komponenten_und_fehlende_koerper() {
        let mut v = ansicht("a", [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], 0.0, &["Rohr", "Rohr", "weg"]);
        v["bodies"][0]["path"] = json!([3]);
        v["bodies"][1]["path"] = json!([4]);
        v["bodies"][2]["drawn"] = json!(false);
        assert_eq!(["Rohr (3) (Rohr (3):2)", "Rohr (Holm:2)", "Rohr (3)", "Rohr (a:b)", "x)", ""].map(ohne_exemplar), [Some("Rohr (3)"), Some("Rohr"), None, None, None, None]);
        let r = [rohr("Rohr (Holm:2)", [0.0, 0.0], [0.0, 500.0]), rohr("Rohr", [300.0, 0.0], [300.0, 500.0]), rohr("weg", [600.0, 0.0], [600.0, 500.0])];
        let t: Vec<_> = r.iter().map(|t| (1, t)).collect();
        let n = setze(&Ansicht::lies(&v, "").unwrap(), &t, &[true; 4], 6.0, FELD, &[]);
        assert_eq!(n.iter().map(|n| (n.koerper.as_str(), n.pfad.clone())).collect::<Vec<_>>(), [("Rohr", json!([4])), ("Rohr", json!([3]))]);
        // Erstes Exemplar versteckt: Das zweite behält seinen eigenen Platz.
        v["bodies"][0]["drawn"] = json!(false);
        let n = setze(&Ansicht::lies(&v, "").unwrap(), &t, &[true; 4], 6.0, FELD, &[]);
        assert_eq!(n.iter().map(|n| (n.teil, n.pfad.clone())).collect::<Vec<_>>(), [(0, json!([4]))]);
    }

    #[test]
    fn kreiszeichen() {
        assert_eq!([1, 20, 21, 35, 36, 50, 51].map(zeichen), ["①", "⑳", "㉑", "㉟", "㊱", "㊿", "51"]);
    }
}
