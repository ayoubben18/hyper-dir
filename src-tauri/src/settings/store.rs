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
