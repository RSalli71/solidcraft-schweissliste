//! Deutsch oder Englisch. SolidCraft sagt einem Plugin nicht, in welcher Sprache es läuft (0.71.0),
//! darum wählt der Benutzer im Dialog. Die Wahl gilt für den laufenden Aufruf.
use std::cell::Cell;

pub const DE: &str = "de";
pub const EN: &str = "en";

thread_local! {
    static ENGLISCH: Cell<bool> = const { Cell::new(false) };
}

pub fn setze(sprache: &str) {
    ENGLISCH.with(|e| e.set(sprache == EN));
}
pub fn englisch() -> bool {
    ENGLISCH.with(|e| e.get())
}
/// Text der gewählten Sprache aus (deutsch, englisch).
pub fn t<'a>(de: &'a str, en: &'a str) -> &'a str {
    if englisch() { en } else { de }
}

/// `format!` mit einem deutschen und einem englischen Muster.
#[macro_export]
macro_rules! tf {
    ($de:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::sprache::englisch() { format!($en $(, $a)*) } else { format!($de $(, $a)*) }
    };
}
