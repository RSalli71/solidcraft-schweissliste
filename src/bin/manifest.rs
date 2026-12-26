//! Schreibt plugin.json aus den Tabellen: `cargo run --bin manifest -- <ziel.json>`.
fn main() {
    let ziel = std::env::args().nth(1).expect("Zielpfad fehlt");
    let m = schweissliste::liste::manifest(env!("CARGO_PKG_VERSION"));
    // Kompakt: SolidCraft begrenzt plugin.json auf 16 KiB.
    let text = serde_json::to_string(&m).expect("JSON");
    std::fs::write(&ziel, text.as_bytes()).expect("schreiben");
    println!("{ziel}: {} Bytes", text.len());
}
