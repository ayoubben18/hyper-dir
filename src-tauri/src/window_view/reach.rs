//! What a Window opens on (`Opening`), and `reach`: how a caller outside the app's Windows
//! (`hd`, Finder) gets a Window showing a target without opening a duplicate, or a Window
//! asked to add a folder it could not open.

use serde::Deserialize;
use specta::Type;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

use super::view::{OpenTarget, Place, WindowView};
use super::visibility::{Hideable, Visibility};
use super::{change, follow, lifecycle, not_registered, registered, views};
use crate::error::CoreResult;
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
    /// Several Projects, each with all its Worktrees.
    Group { paths: Vec<PathBuf> },
}

/// What a caller outside the app's Windows asks `reach` for.
pub enum Reach {
    /// The Window showing exactly the Opening's target, else a new one; then land on it.
    Show(Opening),
    /// The focused Window (else any), with the Projects panel's add card inspecting
    /// `folder`: a folder the caller could not open, for the card to show why.
    AddProject { folder: PathBuf },
}

/// `show`: fronts the Window showing exactly the target, else opens one, then lands on it:
/// a `folder` expanded and scrolled into view, a `file` a kept Tab. An `everything` Window
/// never matches; a `file` matches its Worktree's or its Project's Window, a `folder` its
/// Worktree's. Errors as `window_open` (`notRegistered`, or the path's confinement).
/// `addProject`: fronts the focused Window, any open one, or the last Window (closed, its
/// view kept), and sets its view's `addRequest`. Builds native Windows, so call it off the
/// main thread.
pub fn reach(app: &AppHandle, reach: Reach) -> CoreResult<String> {
    match reach {
        Reach::Show(opening) => show(app, opening),
        Reach::AddProject { folder } => add_project(app, folder),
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
    if let Some(land) = &target.land {
        change(app, &label, |view| land.apply(view))?;
        if let Some(window) = app.get_webview_window(&label) {
            follow(app, &window, &land.project, &land.worktree);
        }
    }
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

/// Opens a new Window showing `opening` and returns its label.
pub fn open(app: &AppHandle, opening: Opening) -> CoreResult<String> {
    lifecycle::open(app, Target::resolve(app, opening)?.seed())
}

/// An Opening checked against the Registry: what a Window showing it shows, and where it
/// lands.
struct Target {
    visibility: Visibility,
    /// A file's Project: a Window showing the whole Project shows the file too.
    file_project: Option<PathBuf>,
    land: Option<Land>,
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
        let registry = app.state::<RegistryState>().current();
        let shows = |visibility| Self {
            visibility,
            file_project: None,
            land: None,
        };
        Ok(match opening {
            Opening::Everything => shows(Visibility::default()),
            Opening::Project { path } => {
                registered(app, &Hideable::Project(path.clone()))?;
                shows(Visibility::only_projects([path]))
            }
            Opening::Group { paths } => {
                if paths.is_empty() {
                    return Err(not_registered("a group names at least one Project".into()));
                }
                for path in &paths {
                    registered(app, &Hideable::Project(path.clone()))?;
                }
                shows(Visibility::only_projects(paths))
            }
            Opening::Worktree { path } => {
                let project = owner(&registry, &path)?;
                shows(Visibility::only_worktree(project, path))
            }
            Opening::Folder { worktree, folder } => Self::landing(app, worktree, folder, false)?,
            Opening::File { worktree, path } => Self::landing(app, worktree, path, true)?,
        })
    }

    fn landing(app: &AppHandle, worktree: PathBuf, path: PathBuf, file: bool) -> CoreResult<Self> {
        let confined = worktree_files::confine(app, &worktree, &path)?;
        let project = confined.project().to_owned();
        Ok(Self {
            visibility: Visibility::only_worktree(project.clone(), worktree.clone()),
            file_project: file.then(|| project.clone()),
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
        if let Some(land) = &self.land {
            land.apply(&mut view);
        }
        view
    }

    /// A Window with `visibility` shows exactly this target: it was opened on it (or on a
    /// file's Project) and has hidden or shown nothing since. Never an `everything` Window.
    fn shown_exactly_by(&self, visibility: &Visibility) -> bool {
        if self.visibility.hides_no_project() {
            return false;
        }
        *visibility == self.visibility
            || (self.file_project.as_ref())
                .is_some_and(|project| *visibility == Visibility::only_projects([project.clone()]))
    }
}

impl Land {
    fn apply(&self, view: &mut WindowView) {
        if self.file {
            let target = OpenTarget {
                worktree: self.worktree.clone(),
                path: self.path.clone(),
                line: None,
                place: Place::Here,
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

fn owner(registry: &Registry, worktree: &Path) -> CoreResult<PathBuf> {
    registry
        .owner_of(worktree)
        .map(|project| project.path.clone())
        .ok_or_else(|| {
            not_registered(format!(
                "{} is not a Worktree of a registered Project",
                worktree.display()
            ))
        })
}
