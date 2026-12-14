//! Paths opened from outside the app: `hd`, the Finder Quick Action, Finder's Open With and
//! a drop on the Dock icon all reach the app as macOS's open-documents request, which Tauri
//! delivers as `RunEvent::Opened`, at a cold launch too. Each path is registered (a file
//! through its folder) and shown through `window_view::reach`; a path the Registry refuses
//! goes to a Window's add card instead, whose own inspection says why. Nothing returns to
//! the caller.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, Url};

use crate::error::CoreResult;
use crate::registry::{self, Registration, ResolvedFrom};
use crate::window_view::{self, Opening, Reach};

pub struct OpenPathsState {
    /// Paths delivered before `setup` ran; `None` once it has.
    early: Mutex<Option<Vec<PathBuf>>>,
    /// One delivery at a time, so two for the same target never open two Windows.
    opening: Mutex<()>,
}

impl Default for OpenPathsState {
    fn default() -> Self {
        Self {
            early: Mutex::new(Some(Vec::new())),
            opening: Mutex::new(()),
        }
    }
}

/// Call from the run loop on `RunEvent::Opened`. Only `file://` URLs are paths; others are
/// ignored. Before `setup` the paths wait; after, they open on a blocking thread.
pub fn opened(app: &AppHandle, urls: Vec<Url>) {
    let paths: Vec<PathBuf> = (urls.iter())
        .filter(|url| url.scheme() == "file")
        .filter_map(|url| url.to_file_path().ok())
        .collect();
    if paths.is_empty() {
        return;
    }
    if let Some(early) = app.state::<OpenPathsState>().early.lock().unwrap().as_mut() {
        early.extend(paths);
        return;
    }
    spawn(app, paths);
}

/// Call last in setup, once `window_view::setup` has opened the stored Windows: opens the
/// paths delivered meanwhile.
pub fn setup(app: &AppHandle) {
    let early = app.state::<OpenPathsState>().early.lock().unwrap().take();
    if let Some(paths) = early.filter(|paths| !paths.is_empty()) {
        spawn(app, paths);
    }
}

fn spawn(app: &AppHandle, paths: Vec<PathBuf>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || open(&app, paths));
}

/// Several paths that are all Projects open as one `group` Window; otherwise each path is
/// reached on its own. Refusals go to a Window's add card last, so that card is in front;
/// the rest still open.
fn open(app: &AppHandle, paths: Vec<PathBuf>) {
    let state = app.state::<OpenPathsState>();
    let _one_at_a_time = state.opening.lock().unwrap();
    let (mut openings, mut refused) = (Vec::new(), Vec::new());
    for path in paths {
        match opening_for(&path, |folder| registry::register(app, folder)) {
            Ok(opening) => openings.push(opening),
            Err(folder) => refused.push(folder),
        }
    }
    // Nothing returns to the caller, so a failure here has nobody to tell: a target `reach`
    // refuses after registering (the Project removed meanwhile, a path under `.git`), or a
    // Window that could not be built.
    for opening in grouped(openings) {
        let _ = window_view::reach(app, Reach::Show(opening));
    }
    for folder in refused {
        let _ = window_view::reach(app, Reach::AddProject { folder });
    }
}

/// What a Window shows for `path`, after `register` registers its Project. `Err` names the
/// folder the add card inspects: the path's folder (its parent, for a file), or the path
/// itself when it does not exist.
fn opening_for(
    path: &Path,
    register: impl Fn(&Path) -> CoreResult<Registration>,
) -> Result<Opening, PathBuf> {
    let path = fs::canonicalize(path).map_err(|_| path.to_owned())?;
    if path.is_dir() {
        let registration = register(&path).map_err(|_| path.clone())?;
        return folder_opening(registration).ok_or(path);
    }
    let folder = path.parent().unwrap_or(&path).to_owned();
    let registration = register(&folder).map_err(|_| folder.clone())?;
    let relative = relative_to(&registration.worktree, &path).ok_or(folder)?;
    Ok(Opening::File {
        worktree: registration.worktree,
        path: relative,
    })
}

/// `None` only if discovery placed the folder outside its own Worktree.
fn folder_opening(registration: Registration) -> Option<Opening> {
    Some(match registration.resolved_from {
        None => Opening::Project {
            path: registration.project,
        },
        Some(ResolvedFrom::LinkedWorktree { folder }) => Opening::Worktree { path: folder },
        Some(ResolvedFrom::Subfolder { folder }) => Opening::Folder {
            folder: relative_to(&registration.worktree, &folder)?,
            worktree: registration.worktree,
        },
    })
}

/// `Opening::Folder` and `Opening::File` take paths relative to their Worktree: `reach`
/// confines them and refuses an absolute one. Both sides here are canonical.
fn relative_to(worktree: &Path, path: &Path) -> Option<PathBuf> {
    path.strip_prefix(worktree).ok().map(Path::to_owned)
}

/// Two or more Projects become one `group` (each named once); any other mix stays apart.
fn grouped(openings: Vec<Opening>) -> Vec<Opening> {
    let all_projects = openings.len() > 1
        && (openings.iter()).all(|opening| matches!(opening, Opening::Project { .. }));
    if !all_projects {
        return openings;
    }
    let mut seen = HashSet::new();
    let paths = (openings.into_iter())
        .filter_map(|opening| match opening {
            Opening::Project { path } => Some(path),
            _ => None,
        })
        .filter(|path| seen.insert(path.clone()))
        .collect();
    vec![Opening::Group { paths }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixtures::{TempDir, git};
    use std::os::unix::fs::PermissionsExt;

    /// app (with `src/my file.rs` and a linked Worktree app-feat), api, and a folder outside
    /// any repository.
    struct Folders {
        temp: TempDir,
        app: PathBuf,
        feat: PathBuf,
        api: PathBuf,
        plain: PathBuf,
    }

    fn folders() -> Folders {
        let temp = TempDir::new();
        let [app, feat, api, plain] =
            ["app", "app-feat", "api", "plain"].map(|name| temp.0.join(name));
        for folder in [&app, &api, &plain] {
            fs::create_dir_all(folder.join("src")).unwrap();
        }
        fs::write(app.join("src/my file.rs"), "").unwrap();
        fs::write(plain.join("notes.md"), "").unwrap();
        for repository in [&app, &api] {
            git(repository, &["init", "-q", "-b", "main"]);
            git(repository, &["add", "."]);
            git(
                repository,
                &["commit", "-q", "--allow-empty", "-m", "first"],
            );
        }
        git(
            &app,
            &[
                "worktree",
                "add",
                "-q",
                feat.to_str().unwrap(),
                "-b",
                "feat",
            ],
        );
        fs::create_dir_all(feat.join("src")).unwrap();
        Folders {
            temp,
            app,
            feat,
            api,
            plain,
        }
    }

    fn opening(path: &Path) -> Result<Opening, PathBuf> {
        opening_for(path, registry::discovered)
    }

    /// The Opening's kind and its paths as given (a folder or file relative to its Worktree,
    /// which is what `window_view::reach` confines).
    fn shape(opening: &Opening) -> (&'static str, Vec<PathBuf>) {
        match opening {
            Opening::Everything => ("everything", vec![]),
            Opening::Project { path } => ("project", vec![path.clone()]),
            Opening::Worktree { path } => ("worktree", vec![path.clone()]),
            Opening::Folder { worktree, folder } => {
                ("folder", vec![worktree.clone(), folder.clone()])
            }
            Opening::File { worktree, path } => ("file", vec![worktree.clone(), path.clone()]),
            Opening::Group { paths } => ("group", paths.clone()),
        }
    }

    fn opens(path: &Path) -> (&'static str, Vec<PathBuf>) {
        shape(&opening(path).unwrap())
    }

    #[test]
    fn each_path_opens_on_what_it_is_inside_its_project() {
        let f = folders();

        assert_eq!(opens(&f.app), ("project", vec![f.app.clone()]));
        assert_eq!(opens(&f.feat), ("worktree", vec![f.feat.clone()]));
        assert_eq!(
            opens(&f.app.join("src")),
            ("folder", vec![f.app.clone(), "src".into()])
        );
        assert_eq!(
            opens(&f.feat.join("src")),
            ("folder", vec![f.feat.clone(), "src".into()])
        );
        assert_eq!(
            opens(&f.app.join("src/my file.rs")),
            ("file", vec![f.app.clone(), "src/my file.rs".into()])
        );
        assert_eq!(
            opens(&f.app.join("src/..")),
            ("project", vec![f.app.clone()])
        );
    }

    #[test]
    fn a_path_outside_any_repository_is_refused_naming_the_folder_the_add_card_inspects() {
        let f = folders();
        let missing = f.temp.0.join("gone");

        assert_eq!(opening(&f.plain).unwrap_err(), f.plain);
        assert_eq!(opening(&f.plain.join("notes.md")).unwrap_err(), f.plain);
        assert_eq!(opening(&missing).unwrap_err(), missing);
    }

    #[test]
    fn several_projects_open_as_one_group_named_once_and_any_other_mix_opens_one_per_path() {
        let f = folders();
        let project = |path: &PathBuf| Opening::Project { path: path.clone() };
        let shapes =
            |openings: Vec<Opening>| grouped(openings).iter().map(shape).collect::<Vec<_>>();

        assert_eq!(
            shapes(vec![project(&f.app), project(&f.api), project(&f.app)]),
            [("group", vec![f.app.clone(), f.api.clone()])]
        );
        assert_eq!(
            shapes(vec![project(&f.app)]),
            [("project", vec![f.app.clone()])]
        );
        let worktree = Opening::Worktree {
            path: f.feat.clone(),
        };
        assert_eq!(
            shapes(vec![project(&f.api), worktree]),
            [
                ("project", vec![f.api.clone()]),
                ("worktree", vec![f.feat.clone()])
            ]
        );
    }

    /// `resources/hd` run by `sh` in `cwd` with `args`, a stub `open` first on PATH that
    /// prints its arguments: its exit code, and the arguments `open` got (`None`: not run).
    fn hd(cwd: &Path, args: &[&str]) -> (i32, Option<Vec<String>>) {
        let stub = TempDir::new();
        let open = stub.0.join("open");
        fs::write(&open, "#!/bin/sh\necho open\nprintf '%s\\n' \"$@\"\n").unwrap();
        fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", stub.0.display(), std::env::var("PATH").unwrap());
        let output = std::process::Command::new("sh")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/hd"))
            .args(args)
            .current_dir(cwd)
            .env("PATH", path)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let opened =
            (stdout.strip_prefix("open\n")).map(|args| args.lines().map(str::to_owned).collect());
        (output.status.code().unwrap(), opened)
    }

    fn text(path: PathBuf) -> String {
        path.to_str().unwrap().to_owned()
    }

    #[test]
    fn hd_hands_the_app_absolute_paths_the_current_folder_by_default() {
        let f = folders();
        fs::create_dir_all(f.app.join("-x")).unwrap();
        fs::create_dir_all(f.app.join("-")).unwrap();
        let app = |paths: &[PathBuf]| {
            let mut args = vec!["-a".to_owned(), "hyper-dir".to_owned()];
            args.extend(paths.iter().cloned().map(text));
            (0, Some(args))
        };

        assert_eq!(hd(&f.app.join("src"), &[]), app(&[f.app.join("src")]));
        assert_eq!(
            hd(&f.app, &["src", "src/my file.rs", "-x", "-"]),
            app(&[
                f.app.join("src"),
                f.app.join("src/my file.rs"),
                f.app.join("-x"),
                f.app.join("-"),
            ])
        );
    }

    #[test]
    fn hd_opens_nothing_when_a_path_is_missing_or_outside_a_repository() {
        let f = folders();
        let gone = text(f.temp.0.join("gone"));
        let plain = text(f.plain.clone());

        assert_eq!(hd(&f.app, &["src", &gone]), (1, None));
        assert_eq!(hd(&f.app, &["src", &plain]), (1, None));
        assert_eq!(hd(&f.plain, &[]), (1, None));
    }
}
