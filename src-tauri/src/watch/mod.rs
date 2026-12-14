//! The app's one file watcher. A feature module asks the managed `Watcher` for a `Watch` on a
//! folder and receives debounced `Batch`es of what changed under it; only this module talks to
//! the OS. One debounce window serves every watch, so an editor's save (temp file, rename)
//! arrives as one batch.

use notify_debouncer_full::{
    Config, DebounceEventResult, Debouncer, NoCache, new_debouncer_opt,
    notify::{RecommendedWatcher, RecursiveMode},
};
use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Manager};

use crate::error::{CoreError, CoreErrorKind, CoreResult};

const DEBOUNCE: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// Everything under the path.
    Recursive,
    /// The folder itself and its direct children.
    Folder,
}

/// What changed under one watched path during one debounce window.
#[derive(Debug, Clone)]
pub struct Batch {
    /// Absolute and deduplicated; empty only when `rescan` is set.
    pub paths: Vec<PathBuf>,
    /// Events were dropped: re-read everything under the watched path.
    pub rescan: bool,
}

type OnBatch = Arc<dyn Fn(Batch) + Send + Sync>;

/// Managed State; created by `setup` before any feature module's `setup`.
pub struct Watcher(Option<Arc<Shared>>);

/// Batches flow for as long as this is held; dropping it stops them.
#[must_use = "dropping a Watch stops it"]
pub struct Watch {
    shared: Arc<Shared>,
    id: u64,
}

/// Lock order: `debouncer`, then `routes`. The debouncer is held across every change to the
/// OS watch set so concurrent watches on one path agree on its mode.
struct Shared {
    debouncer: Mutex<Debouncer<RecommendedWatcher, NoCache>>,
    routes: Arc<Mutex<Routes>>,
}

#[derive(Default)]
struct Routes {
    next_id: u64,
    routes: HashMap<u64, Route>,
}

struct Route {
    path: PathBuf,
    depth: Depth,
    on_batch: OnBatch,
    /// The watched path itself disappeared; it has had its one batch.
    gone: bool,
}

/// Call before any feature module's `setup`. If the OS watcher can't start, the app still
/// runs and every `watch` fails.
pub fn setup(app: &AppHandle) {
    app.manage(Watcher::start());
}

impl Watcher {
    fn start() -> Self {
        let routes = Arc::new(Mutex::new(Routes::default()));
        let routing = routes.clone();
        // No file-id cache: it stats every file under a recursive watch up front (minutes of
        // CPU over a few Worktrees' `node_modules`) only to pair renames, and a batch needs
        // just the paths that changed.
        let debouncer = new_debouncer_opt::<_, RecommendedWatcher, _>(
            Config::default().with_timeout(DEBOUNCE),
            move |result: DebounceEventResult| {
                let deliveries = routing.lock().unwrap().route(result);
                for (on_batch, batch) in deliveries {
                    on_batch(batch);
                }
            },
            NoCache,
        );
        Watcher(debouncer.ok().map(|debouncer| {
            Arc::new(Shared {
                debouncer: Mutex::new(debouncer),
                routes,
            })
        }))
    }

    /// Starts delivering batches for `path` to `on_batch`, which runs on the watcher's thread:
    /// it must not block on git or I/O for longer than one batch. A missing `path` fails as
    /// `folderMissing`; a watched path that disappears delivers its own path once, then nothing.
    pub fn watch(
        &self,
        path: &Path,
        depth: Depth,
        on_batch: impl Fn(Batch) + Send + Sync + 'static,
    ) -> CoreResult<Watch> {
        let Some(shared) = &self.0 else {
            return Err(CoreError::new(
                CoreErrorKind::Io,
                "file watching is unavailable",
            ));
        };
        // Events arrive with resolved paths (`/var` is `/private/var` on macOS).
        let path = fs::canonicalize(path).map_err(open_error)?;
        let debouncer = &mut *shared.debouncer.lock().unwrap();
        let (id, before, after) = {
            let mut routes = shared.routes.lock().unwrap();
            let before = routes.mode(&path);
            let id = routes.next_id;
            routes.next_id += 1;
            routes.routes.insert(
                id,
                Route {
                    path: path.clone(),
                    depth,
                    on_batch: Arc::new(on_batch),
                    gone: false,
                },
            );
            (id, before, routes.mode(&path))
        };
        if let Some(mode) = after.filter(|mode| Some(*mode) != before)
            && let Err(error) = debouncer.watch(&path, mode)
        {
            shared.routes.lock().unwrap().routes.remove(&id);
            return Err(CoreError::new(CoreErrorKind::Io, error.to_string()));
        }
        Ok(Watch {
            shared: shared.clone(),
            id,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let debouncer = &mut *self.shared.debouncer.lock().unwrap();
        let (path, before, after) = {
            let mut routes = self.shared.routes.lock().unwrap();
            let before = routes.mode(&routes.routes[&self.id].path);
            let path = routes.routes.remove(&self.id).unwrap().path;
            let after = routes.mode(&path);
            (path, before, after)
        };
        // A path that is already gone may fail to unwatch; there is nothing left to stop.
        let _ = match after {
            None => debouncer.unwatch(&path),
            Some(mode) if Some(mode) != before => debouncer.watch(&path, mode),
            Some(_) => Ok(()),
        };
    }
}

impl Routes {
    /// The OS mode `path` needs for the routes on it, or `None` when nothing watches it.
    fn mode(&self, path: &Path) -> Option<RecursiveMode> {
        let mut depths = self
            .routes
            .values()
            .filter(|route| route.path == path)
            .map(|route| route.depth)
            .peekable();
        depths.peek()?;
        Some(if depths.any(|depth| depth == Depth::Recursive) {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        })
    }

    /// Splits one debounced result into a batch per route it touches. A rescan with no path
    /// reaches every route; one with paths reaches the routes above or below them.
    fn route(&mut self, result: DebounceEventResult) -> Vec<(OnBatch, Batch)> {
        let mut changed = BTreeSet::new();
        let mut rescans = Vec::new();
        let mut rescan_all = false;
        match result {
            Ok(events) => {
                for event in events {
                    if event.need_rescan() {
                        rescan_all |= event.paths.is_empty();
                        rescans.extend(event.paths.iter().cloned());
                    }
                    changed.extend(event.event.paths);
                }
            }
            Err(errors) => {
                for error in errors {
                    rescan_all |= error.paths.is_empty();
                    rescans.extend(error.paths);
                }
            }
        }

        let mut deliveries = Vec::new();
        for route in self.routes.values_mut().filter(|route| !route.gone) {
            let paths: Vec<PathBuf> = changed
                .iter()
                .filter(|path| route.contains(path))
                .cloned()
                .collect();
            let rescan = rescan_all
                || rescans
                    .iter()
                    .any(|path| path.starts_with(&route.path) || route.path.starts_with(path));
            if paths.is_empty() && !rescan {
                continue;
            }
            route.gone = paths.contains(&route.path) && !route.path.exists();
            deliveries.push((route.on_batch.clone(), Batch { paths, rescan }));
        }
        deliveries
    }
}

impl Route {
    fn contains(&self, path: &Path) -> bool {
        match self.depth {
            Depth::Recursive => path.starts_with(&self.path),
            Depth::Folder => path == self.path || path.parent() == Some(&self.path),
        }
    }
}

fn open_error(error: io::Error) -> CoreError {
    match error.kind() {
        io::ErrorKind::NotFound => CoreError::new(CoreErrorKind::FolderMissing, error.to_string()),
        _ => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::TempDir;
    use std::sync::mpsc::{self, Receiver};

    fn watch(watcher: &Watcher, path: &Path, depth: Depth) -> (Watch, Receiver<Batch>) {
        let (sender, receiver) = mpsc::channel();
        let watch = watcher
            .watch(path, depth, move |batch| {
                let _ = sender.send(batch);
            })
            .unwrap();
        (watch, receiver)
    }

    /// Waits for a batch naming `path`; earlier batches (the OS settling) are skipped.
    fn receives(receiver: &Receiver<Batch>, path: &Path) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            match receiver.recv_timeout(left) {
                Ok(batch) if batch.paths.iter().any(|changed| changed == path) => return true,
                Ok(_) => {}
                Err(_) => return false,
            }
        }
        false
    }

    fn names(receiver: &Receiver<Batch>, path: &Path) -> bool {
        receiver
            .try_iter()
            .any(|batch| batch.paths.iter().any(|changed| changed == path))
    }

    #[test]
    fn overlapping_watches_each_get_their_share_and_a_dropped_watch_gets_nothing() {
        let temp = TempDir::new();
        let deep = temp.0.join("src/deep");
        fs::create_dir_all(&deep).unwrap();
        let watcher = Watcher::start();
        let (_recursive, everything) = watch(&watcher, &temp.0, Depth::Recursive);
        let (_folder, top) = watch(&watcher, &temp.0, Depth::Folder);
        let (dropped, gone) = watch(&watcher, &deep, Depth::Recursive);

        let nested = deep.join("a.rs");
        fs::write(&nested, "a").unwrap();
        assert!(
            receives(&everything, &nested),
            "recursive watch missed a nested file"
        );
        assert!(
            receives(&gone, &nested),
            "the deeper watch missed its own file"
        );
        assert!(
            !names(&top, &nested),
            "a Folder watch got a file two levels down"
        );

        drop(dropped);
        let shallow = temp.0.join("b.rs");
        let later = deep.join("c.rs");
        fs::write(&shallow, "b").unwrap();
        fs::write(&later, "c").unwrap();
        assert!(
            receives(&top, &shallow),
            "Folder watch missed a direct child"
        );
        assert!(receives(&everything, &later));
        assert!(!names(&gone, &later), "a dropped Watch still got a batch");
    }

    #[test]
    fn a_missing_path_fails_as_folder_missing() {
        let temp = TempDir::new();
        let error = Watcher::start()
            .watch(&temp.0.join("nope"), Depth::Folder, |_| {})
            .err()
            .unwrap();
        assert!(matches!(error.kind, CoreErrorKind::FolderMissing));
    }
}
