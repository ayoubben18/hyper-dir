use std::{fs, io, path::PathBuf};

use super::Settings;

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Never fails: a missing file gives defaults, and an unreadable one is kept aside
    /// as `settings.json.bad` so the next save does not overwrite it.
    pub fn load(&self) -> Settings {
        let parsed = fs::read(&self.path).and_then(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        });
        match parsed {
            Ok(settings) => settings,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
            Err(_) => {
                let _ = fs::rename(&self.path, self.path.with_extension("json.bad"));
                Settings::default()
            }
        }
    }

    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(settings)?)?;
        fs::rename(&temp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Density;

    /// A `settings.json` path in a fresh folder of its own.
    fn store_in(name: &str) -> Store {
        let dir =
            std::env::temp_dir().join(format!("hyper-dir-settings-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Store::new(dir.join("settings.json"))
    }

    #[test]
    fn unreadable_file_is_kept_aside_and_settings_start_from_defaults() {
        let store = store_in("unreadable");
        fs::write(&store.path, "{ not json").unwrap();

        assert_eq!(store.load(), Settings::default());
        let kept = store.path.with_extension("json.bad");
        assert_eq!(fs::read_to_string(kept).unwrap(), "{ not json");
        assert!(!store.path.exists());
    }

    #[test]
    fn missing_fields_take_defaults_and_unknown_fields_are_ignored() {
        let store = store_in("partial");
        fs::write(&store.path, r#"{ "density": "roomy", "fromTheFuture": 1 }"#).unwrap();

        let expected = Settings {
            density: Density::Roomy,
            ..Settings::default()
        };
        assert_eq!(store.load(), expected);
        assert!(!store.path.with_extension("json.bad").exists());
    }

    #[test]
    fn saved_settings_load_back_unchanged() {
        let store = store_in("round-trip");
        let saved = Settings {
            density: Density::Compact,
            dark_theme: "mine".into(),
            revision: 7,
            ..Settings::default()
        };

        store.save(&saved).unwrap();

        assert_eq!(store.load(), saved);
    }
}
