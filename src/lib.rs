//! SolidCraft-Plugin: Stückliste Schweißteil (Sägelängen und Schnittwinkel als Tabelle auf dem Blatt).

pub mod liste;
pub mod mass;
pub mod nummern;
pub mod sprache;

#[cfg(target_arch = "wasm32")]
mod plugin {
    use crate::liste::{self, Fehler};
    use crate::sprache::t;
    use crate::tf;
    use serde_json::Value;

    wit_bindgen::generate!({
        world: "command-dialog-plugin",
        path: "wit",
        generate_all,
    });

    use craft::plugin::{commands, user_storage};
    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};

    struct Plugin;

    fn wandle(f: Fehler) -> PluginError {
        match f {
            Fehler::Eingabe(field, reason) => PluginError::InvalidInput(FieldFailure { field, reason }),
            Fehler::Befehl(command, reason) => PluginError::CommandFailed(CommandFailure { command, reason }),
        }
    }

    /// Führt `bau` mit dem echten Befehlsaufruf aus. Abbruch, fehlende Erlaubnis, Grenzen usw.
    /// gehen unverändert an SolidCraft zurück.
    fn mit_solidcraft<B>(bau: B) -> Result<String, PluginError>
    where
        B: FnOnce(&mut dyn FnMut(&str, Value) -> Result<Value, Fehler>) -> Result<Value, Fehler>,
    {
        let mut durchreichen: Option<PluginError> = None;
        let ergebnis = bau(&mut |befehl: &str, args: Value| {
            let antwort = match commands::run(befehl, &args.to_string()) {
                Ok(a) => a,
                Err(PluginError::CommandFailed(c)) => return Err(Fehler::Befehl(c.command, c.reason)),
                Err(andere) => {
                    durchreichen = Some(andere);
                    return Err(Fehler::Befehl(befehl.into(), t("abgebrochen", "cancelled").into()));
                }
            };
            serde_json::from_str(&antwort).map_err(|e| Fehler::Befehl(befehl.into(), tf!("Antwort kein JSON: {e}", "reply is not JSON: {e}")))
        });
        if let Some(e) = durchreichen {
            return Err(e);
        }
        Ok(ergebnis.map_err(wandle)?.to_string())
    }

    /// Zuletzt gewählte Sprache, gilt für alle Konstruktionen dieses Benutzers.
    fn gemerkt() -> Option<String> {
        serde_json::from_str(&user_storage::get("sprache").ok()??).ok()
    }

    fn kenne(entry: &str) -> Result<(), PluginError> {
        if entry == liste::ENTRY {
            Ok(())
        } else {
            Err(PluginError::Unsupported(format!("unknown entry '{entry}'")))
        }
    }

    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            kenne(&entry)?;
            let p: Value = serde_json::from_str(&params).map_err(|e| {
                PluginError::InvalidInput(FieldFailure { field: "params".into(), reason: e.to_string() })
            })?;
            let a = liste::pruefe(&p).map_err(wandle)?;
            let antwort = mit_solidcraft(|run| liste::baue(&a, run))?;
            if gemerkt().as_deref() != Some(a.sprache) {
                // Geschrieben wird erst nach dem Lauf: Hält gerade ein anderer Lauf die Einstellungen, verwirft
                // SolidCraft den ganzen Lauf mit der Bitte, ihn zu wiederholen. Darum nur bei einem Wechsel.
                let _ = user_storage::set("sprache", &Value::from(a.sprache).to_string());
            }
            Ok(antwort)
        }
    }

    impl exports::craft::plugin::dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, _values: String) -> Result<String, PluginError> {
            kenne(&entry)?;
            let sprache = gemerkt();
            mit_solidcraft(|run| liste::dialog(run, sprache.as_deref()))
        }
    }

    export!(Plugin);
}
