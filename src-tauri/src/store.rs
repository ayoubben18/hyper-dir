//! One persisted JSON file and its in-memory copy, shared by every Window.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use crate::error::CoreResult;

/// A value kept in a `Store`. Its `revision` goes out with every payload so the UI can
/// drop anything older than what it holds.
pub trait Persisted: Serialize + DeserializeOwned + Default + Clone {
    fn revision_mut(&mut self) -> &mut u32;
}

pub struct Store<T> {
    path: PathBuf,
    /// Held across the save so concurrent updates apply one after another.
    current: Mutex<T>,
}

impl<T: Persisted> Store<T> {
    /// Never fails. A missing file gives `T::default()`; fields the file lacks take their
    /// defaults (give `T` `#[serde(default)]`) and unknown ones are ignored. A file that
    /// still won't read is renamed to `<name>.json.bad`, so the next save does not
    /// overwrite it, and the value starts from defaults.
    pub fn open(path: PathBuf) -> Self {
        let current = Mutex::new(load(&path));
        Self { path, current }
    }

    pub fn current(&self) -> T {
        self.current.lock().unwrap().clone()
    }

    /// Applies `change` to a copy, bumps the revision and writes the file atomically; only
    /// then does the copy become current. If `change` or the write fails, nothing changes.
    pub fn update(&self, change: impl FnOnce(&mut T) -> CoreResult<()>) -> CoreResult<T> {
        let mut current = self.current.lock().unwrap();
        let mut next = current.clone();
        change(&mut next)?;
        *next.revision_mut() += 1;
        save(&self.path, &next)?;
        *current = next.clone();
        Ok(next)
    }
}

fn load<T: Persisted>(path: &Path) -> T {
    let parsed = fs::read(path).and_then(|bytes| {
        serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    });
    match parsed {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => T::default(),
        Err(_) => {
            let _ = fs::rename(path, path.with_extension("json.bad"));
            T::default()
        }
    }
}

fn save<T: Persisted>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Sample {
        name: String,
        count: u32,
        revision: u32,
    }

    impl Default for Sample {
        fn default() -> Self {
            Self {
                name: "default".into(),
                count: 0,
                revision: 0,
            }
        }
    }

    impl Persisted for Sample {
        fn revision_mut(&mut self) -> &mut u32 {
            &mut self.revision
        }
    }

    /// A `sample.json` path in a fresh folder of its own.
    fn path_in(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hyper-dir-store-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("sample.json")
    }

    #[test]
    fn unreadable_file_is_kept_aside_and_the_value_starts_from_defaults() {
        let path = path_in("unreadable");
        fs::write(&path, "{ not json").unwrap();

        assert_eq!(
            Store::<Sample>::open(path.clone()).current(),
            Sample::default()
        );
        let kept = path.with_extension("json.bad");
        assert_eq!(fs::read_to_string(kept).unwrap(), "{ not json");
        assert!(!path.exists());
    }

    #[test]
    fn missing_fields_take_defaults_and_unknown_fields_are_ignored() {
        let path = path_in("partial");
        fs::write(&path, r#"{ "count": 3, "fromTheFuture": 1 }"#).unwrap();

        let expected = Sample {
            count: 3,
            ..Sample::default()
        };
        assert_eq!(Store::<Sample>::open(path.clone()).current(), expected);
        assert!(!path.with_extension("json.bad").exists());
    }

    #[test]
    fn an_update_bumps_the_revision_and_loads_back_unchanged() {
        let path = path_in("round-trip");
        let store = Store::<Sample>::open(path.clone());

        let saved = store
            .update(|sample| {
                sample.name = "mine".into();
                Ok(())
            })
            .unwrap();

        let expected = Sample {
            name: "mine".into(),
            revision: 1,
            ..Sample::default()
        };
        assert_eq!(saved, expected);
        assert_eq!(Store::<Sample>::open(path).current(), expected);
    }

    #[test]
    fn a_refused_update_saves_nothing() {
        let path = path_in("refused");
        let store = Store::<Sample>::open(path.clone());

        let refused = store.update(|sample| {
            sample.name = "half done".into();
            Err(crate::error::CoreError::new(
                crate::error::CoreErrorKind::AlreadyRegistered,
                "refused",
            ))
        });

        assert!(refused.is_err());
        assert_eq!(store.current(), Sample::default());
        assert!(!path.exists());
    }
}
