//! What a Window opens on (`Opening`), and `reach`: how a caller outside the app's Windows
//! (`hd`, Finder) gets a Window showing a target without opening a duplicate, or a Window
//! asked to add a folder it could not open.

use serde::Deserialize;
use specta::Type;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Sender},
    thread,
};
use tauri::{AppHandle, Manager};

use super::WindowViewState;
use super::sidebar::Place;
use super::view::{OpenTarget, SplitChoice, WindowView};
use super::visibility::Visibility;
use super::{change, lifecycle, not_registered, registered_owner, registered_project, views};
use crate::error::CoreResult;
use crate::menu::MenuAction;
use crate::registry::{Registry, RegistryState};
use crate::worktree_files;

/// What a new Window shows.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Opening {
    /// Every Project; newcomers show.
    Everything,
    /// One Project with all its Worktrees.
    Project { path: PathBuf },
    /// One Worktree of a Project.
    Worktree { path: PathBuf },
    /// One Worktree, landed on `folder` (relative): it and its ancestors expanded, scrolled
    /// into view.
    Folder { worktree: PathBuf, folder: PathBuf },
    /// One Worktree, with the file (relative) as a kept Tab.
    File { worktree: PathBuf, path: PathBuf },
    /// Chosen Projects, each with all its Worktrees.
    Projects { paths: Vec<PathBuf> },
}

/// What a caller outside the app's Windows asks `reach` for.
#[derive(Debug)]
pub enum Reach {
    /// The Window showing exactly the Opening's target, else a new one; then land on it.
    Show(Opening),
    /// The focused Window (else any), with the Projects panel's add card inspecting
    /// `folder`: a folder the caller could not open, for the card to show why.
    AddProject { folder: PathBuf },
    /// The last focused Window if still open, else any open one, else every stored view
    /// reopened (as a launch does) with the last focused of them in front.
    LastUsed,
    /// The last used Window (as `LastUsed`), asked to act on the action once: its view's
    /// `menuRequest` (an event to a Window that just opened would be lost).
    Ask(MenuAction),
}

/// Queues `reach` and returns at once; safe from any thread, the main one included. One
/// thread runs the queue in the order asked, since building a native Window blocks the
/// thread that asks for it. A failure is dropped: a hotkey, a menu bar click, a relaunch or
/// `hd` has no caller waiting to hear it.
///
/// `show`: fronts the Window showing exactly the target, else opens one, then lands on it:
/// a `folder` expanded and scrolled into view, a `file` a kept Tab. An `everything` Window
/// never matches, so `show(everything)` always opens a new Window; a `file` matches its
/// Worktree's or its Project's Window, a `folder` its Worktree's. Refused as `window_open`
/// is (`notRegistered`, or the path's confinement). `addProject`: fronts the focused
/// Window, any open one, or the last Window (closed, its view kept), and sets its view's
/// `addRequest`. `lastUsed`, `ask`: see `Reach`.
pub fn reach(app: &AppHandle, reach: Reach) {
    let _ = app.state::<WindowViewState>().reaching.send(reach);
}

/// Starts the thread that runs `reach`'s queue.
pub(super) fn reaching(app: &AppHandle) -> Sender<Reach> {
    let (reaching, queued) = mpsc::channel();
    let app = app.clone();
    thread::spawn(move || {
        for reach in queued {
            let _ = run(&app, reach);
        }
    });
    reaching
}

fn run(app: &AppHandle, reach: Reach) -> CoreResult<String> {
    match reach {
        Reach::Show(opening) => show(app, opening),
        Reach::AddProject { folder } => add_project(app, folder),
        Reach::LastUsed => lifecycle::last_used(app),
        Reach::Ask(action) => {
            let label = lifecycle::last_used(app)?;
            change(app, &label, |view| view.request(action))?;
            Ok(label)
        }
    }
}

fn show(app: &AppHandle, opening: Opening) -> CoreResult<String> {
    let target = Target::resolve(app, opening)?;
    let found = views(app)
        .into_iter()
        .find(|(_, view)| target.shown_exactly_by(&view.visibility));
    let Some((label, _)) = found else {
        return lifecycle::open(app, target.seed());
    };
    lifecycle::front(app, &label)?;
    change(app, &label, |view| target.arrive(view))?;
    Ok(label)
}

fn add_project(app: &AppHandle, folder: PathBuf) -> CoreResult<String> {
    let Some(label) = lifecycle::frontmost(app) else {
        let mut view = WindowView::default();
        view.request_add(folder);
        return lifecycle::open(app, view);
    };
    lifecycle::front(app, &label)?;
    change(app, &label, |view| view.request_add(folder))?;
    Ok(label)
}

/// Opens a new Window showing `opening` and returns its label. Builds a native Window, so
/// call it off the main thread.
pub fn open(app: &AppHandle, opening: Opening) -> CoreResult<String> {
    lifecycle::open(app, Target::resolve(app, opening)?.seed())
}

/// An Opening checked against the Registry: what a Window showing it shows, and where it
/// lands.
struct Target {
    visibility: Visibility,
    /// A file's landing also matches a Window showing its whole Project.
    land: Option<Land>,
    /// Where the Files panel goes: the Opening's Project or Worktree, else the Projects.
    place: Place,
}

/// A folder or file in a Window's view, confined to its Worktree.
struct Land {
    project: PathBuf,
    worktree: PathBuf,
    /// Relative, symlinks resolved.
    path: PathBuf,
    file: bool,
}

impl Target {
    /// Paths are checked against the Registry (`notRegistered`); a file or folder is
    /// confined to its Worktree.
    fn resolve(app: &AppHandle, opening: Opening) -> CoreResult<Self> {
        Self::of(&app.state::<RegistryState>().current(), opening)
    }

    fn of(registry: &Registry, opening: Opening) -> CoreResult<Self> {
        let shows = |visibility, place| Self {
            visibility,
            land: None,
            place,
        };
        Ok(match opening {
            Opening::Everything => shows(Visibility::default(), Place::Projects),
            Opening::Project { path } => {
                registered_project(registry, &path)?;
                shows(
                    Visibility::only_projects([path.clone()]),
                    Place::Project { path },
                )
            }
            Opening::Projects { paths } => {
                if paths.is_empty() {
                    return Err(not_registered("choose at least one Project".into()));
                }
                for path in &paths {
                    registered_project(registry, path)?;
                }
                shows(Visibility::only_projects(paths), Place::Projects)
            }
            Opening::Worktree { path } => {
                let project = registered_owner(registry, &path)?.path.clone();
                shows(
                    Visibility::only_worktree(project, path.clone()),
                    Place::Worktree { path },
                )
            }
            Opening::Folder { worktree, folder } => {
                Self::landing(registry, worktree, folder, false)?
            }
            Opening::File { worktree, path } => Self::landing(registry, worktree, path, true)?,
        })
    }

    fn landing(
        registry: &Registry,
        worktree: PathBuf,
        path: PathBuf,
        file: bool,
    ) -> CoreResult<Self> {
        let confined = worktree_files::within(registry, &worktree, &path)?;
        let project = confined.project().to_owned();
        Ok(Self {
            visibility: Visibility::only_worktree(project.clone(), worktree.clone()),
            place: Place::Worktree {
                path: worktree.clone(),
            },
            land: Some(Land {
                project,
                worktree,
                path: confined.relative().to_owned(),
                file,
            }),
        })
    }

    /// The view a new Window for this target starts from.
    fn seed(&self) -> WindowView {
        let mut view = WindowView {
            visibility: self.visibility.clone(),
            ..WindowView::default()
        };
        self.arrive(&mut view);
        view
    }

    /// Lands on the target in `view`, and moves its Files panel to the target's place.
    fn arrive(&self, view: &mut WindowView) {
        if let Some(land) = &self.land {
            land.apply(view);
        }
        // Unchecked: a seed's `shown` is not resolved yet; the view's next resolve checks it.
        view.sidebar.go(self.place.clone());
    }

    /// A Window with `visibility` shows exactly this target: it was opened on it (or on a
    /// file's Project) and has hidden or shown nothing since. Never an `everything` Window.
    fn shown_exactly_by(&self, visibility: &Visibility) -> bool {
        if self.visibility.hides_no_project() {
            return false;
        }
        *visibility == self.visibility
            || (self.land.as_ref())
                .filter(|land| land.file)
                .is_some_and(|land| {
                    *visibility == Visibility::only_projects([land.project.clone()])
                })
    }
}

impl Land {
    fn apply(&self, view: &mut WindowView) {
        if self.file {
            let target = OpenTarget {
                worktree: self.worktree.clone(),
                path: self.path.clone(),
                line: None,
                split: SplitChoice::Here,
                keep: true,
                view: None,
                against: None,
            };
            view.open(self.project.clone(), target);
        } else {
            view.land_on(
                self.project.clone(),
                self.worktree.clone(),
                self.path.clone(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CoreErrorKind;
    use crate::git::fixtures::{TempDir, git};
    use crate::window_view::visibility::Hideable;
    use std::{fs, path::Path};

    /// app (Main worktree and app-feat, with `src/a.rs`) and api, registered.
    struct Registered {
        _temp: TempDir,
        app: PathBuf,
        feat: PathBuf,
        api: PathBuf,
        registry: Registry,
    }

    fn registered() -> Registered {
        let temp = TempDir::new();
        let [app, feat, api] = ["app", "app-feat", "api"].map(|name| temp.0.join(name));
        for folder in [&app, &feat, &api] {
            fs::create_dir_all(folder.join("src")).unwrap();
            git(folder, &["init", "-q", "-b", "main"]);
        }
        fs::write(app.join("src/a.rs"), "").unwrap();
        let text = |path: &PathBuf| path.to_str().unwrap().to_owned();
        let (app_text, feat_text, api_text) = (text(&app), text(&feat), text(&api));
        let registry = Registry::of(&[
            (&app_text, &[&app_text, &feat_text]),
            (&api_text, &[&api_text]),
        ]);
        Registered {
            _temp: temp,
            app,
            feat,
            api,
            registry,
        }
    }

    impl Registered {
        fn target(&self, opening: Opening) -> Target {
            Target::of(&self.registry, opening).unwrap()
        }

        fn only_projects(&self, projects: &[&PathBuf]) -> Visibility {
            Visibility::only_projects(projects.iter().map(|path| (*path).clone()))
        }

        fn only_worktree(&self, worktree: &Path) -> Visibility {
            Visibility::only_worktree(self.app.clone(), worktree.to_owned())
        }
    }

    #[test]
    fn a_target_is_matched_only_by_a_window_showing_exactly_it_and_never_by_everything() {
        let r = registered();
        let everything = Visibility::default();

        let all = r.target(Opening::Everything);
        assert!(!all.shown_exactly_by(&everything));

        let project = r.target(Opening::Project {
            path: r.app.clone(),
        });
        assert!(project.shown_exactly_by(&r.only_projects(&[&r.app])));
        assert!(!project.shown_exactly_by(&everything));
        assert!(!project.shown_exactly_by(&r.only_projects(&[&r.app, &r.api])));
        assert!(!project.shown_exactly_by(&r.only_worktree(&r.app)));

        let chosen = r.target(Opening::Projects {
            paths: vec![r.app.clone(), r.api.clone()],
        });
        assert!(chosen.shown_exactly_by(&r.only_projects(&[&r.api, &r.app])));
        assert!(!chosen.shown_exactly_by(&r.only_projects(&[&r.app])));

        let worktree = r.target(Opening::Worktree {
            path: r.feat.clone(),
        });
        assert!(worktree.shown_exactly_by(&r.only_worktree(&r.feat)));
        assert!(!worktree.shown_exactly_by(&r.only_projects(&[&r.app])));

        let mut changed_since = r.only_projects(&[&r.app]);
        changed_since.hide(&Hideable::Worktree(r.feat.clone()), &r.registry);
        assert!(!project.shown_exactly_by(&changed_since));
    }

    #[test]
    fn a_file_matches_its_worktrees_or_its_projects_window_and_a_folder_only_its_worktrees() {
        let r = registered();

        let file = r.target(Opening::File {
            worktree: r.app.clone(),
            path: "src/a.rs".into(),
        });
        assert!(file.shown_exactly_by(&r.only_worktree(&r.app)));
        assert!(file.shown_exactly_by(&r.only_projects(&[&r.app])));
        assert!(!file.shown_exactly_by(&r.only_worktree(&r.feat)));
        assert!(!file.shown_exactly_by(&r.only_projects(&[&r.api])));
        assert!(!file.shown_exactly_by(&Visibility::default()));

        let folder = r.target(Opening::Folder {
            worktree: r.app.clone(),
            folder: "src".into(),
        });
        assert!(folder.shown_exactly_by(&r.only_worktree(&r.app)));
        assert!(!folder.shown_exactly_by(&r.only_projects(&[&r.app])));
        assert!(!folder.shown_exactly_by(&r.only_worktree(&r.feat)));
    }

    #[test]
    fn an_opening_naming_nothing_registered_is_refused() {
        let r = registered();
        let refused = |opening| {
            matches!(
                Target::of(&r.registry, opening).map(|_| ()),
                Err(error) if matches!(error.kind, CoreErrorKind::NotRegistered)
            )
        };
        let stranger = r.app.join("src");

        assert!(refused(Opening::Projects { paths: vec![] }));
        assert!(refused(Opening::Project {
            path: stranger.clone()
        }));
        assert!(refused(Opening::Projects {
            paths: vec![r.app.clone(), stranger.clone()]
        }));
        assert!(refused(Opening::Worktree { path: stranger }));
    }

    #[test]
    fn a_new_window_on_a_folder_lands_on_it_and_on_a_file_keeps_it_as_a_tab() {
        let r = registered();

        let folder = r
            .target(Opening::Folder {
                worktree: r.app.clone(),
                folder: "src".into(),
            })
            .seed();
        assert_eq!(folder.visibility, r.only_worktree(&r.app));
        assert_eq!(
            folder.expanded[&r.app][&r.app],
            [PathBuf::new(), "src".into()].into()
        );
        assert!(
            folder
                .landing
                .is_some_and(|landing| landing.folder == Path::new("src"))
        );
        assert!(folder.tabs.is_empty());
        assert_eq!(
            folder.sidebar.place,
            Place::Worktree {
                path: r.app.clone()
            }
        );
        assert_eq!(folder.sidebar.recents, std::slice::from_ref(&r.app));

        let file = r
            .target(Opening::File {
                worktree: r.app.clone(),
                path: "src/a.rs".into(),
            })
            .seed();
        assert_eq!(file.visibility, r.only_worktree(&r.app));
        assert_eq!(file.tabs.len(), 1);
        assert!(!file.tabs[0].preview);
        assert_eq!(file.tabs[0].file.path, Path::new("src/a.rs"));
        assert_eq!(file.splits[0].tab.as_ref(), Some(&file.tabs[0].file));
    }

    #[test]
    fn a_new_window_on_a_project_or_a_worktree_puts_its_files_panel_there() {
        let r = registered();
        let project = r
            .target(Opening::Project {
                path: r.api.clone(),
            })
            .seed();
        assert_eq!(
            project.sidebar.place,
            Place::Project {
                path: r.api.clone()
            }
        );

        let worktree = r
            .target(Opening::Worktree {
                path: r.feat.clone(),
            })
            .seed();
        assert_eq!(
            worktree.sidebar.place,
            Place::Worktree {
                path: r.feat.clone()
            }
        );
        let chosen = r
            .target(Opening::Projects {
                paths: vec![r.app.clone()],
            })
            .seed();
        assert_eq!(chosen.sidebar.place, Place::Projects);
    }
}
