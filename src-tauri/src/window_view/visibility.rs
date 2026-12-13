use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use crate::registry::{Project, Registry};

/// Which Projects and Worktrees a Window view shows. Each side lists either what it hides
/// (`all`: a Project registered or a Worktree detected later shows) or what it shows
/// (`only`: a newcomer stays hidden).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Visibility {
    pub projects: Showing,
    pub worktrees: Showing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Showing {
    All { hidden: BTreeSet<PathBuf> },
    Only { shown: BTreeSet<PathBuf> },
}

impl Default for Showing {
    fn default() -> Self {
        Self::All {
            hidden: BTreeSet::new(),
        }
    }
}

/// What `window_view_hide` and `window_view_show` act on, by path.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", content = "path", rename_all = "camelCase")]
pub enum Hideable {
    Project(PathBuf),
    Worktree(PathBuf),
}

/// A Project the Window shows, with the Worktrees it shows of it, in Registry order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShownProject {
    pub path: PathBuf,
    pub worktrees: Vec<PathBuf>,
}

impl Showing {
    fn shows(&self, path: &Path) -> bool {
        match self {
            Self::All { hidden } => !hidden.contains(path),
            Self::Only { shown } => shown.contains(path),
        }
    }

    fn show(&mut self, path: &Path) {
        match self {
            Self::All { hidden } => {
                hidden.remove(path);
            }
            Self::Only { shown } => {
                shown.insert(path.to_owned());
            }
        }
    }

    fn hide(&mut self, path: &Path) {
        match self {
            Self::All { hidden } => {
                hidden.insert(path.to_owned());
            }
            Self::Only { shown } => {
                shown.remove(path);
            }
        }
    }

    fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        let (Self::All { hidden: paths } | Self::Only { shown: paths }) = self;
        paths.retain(|path| keep(path));
    }
}

impl Visibility {
    /// Shows only `projects`, each with every Worktree: a newcomer Worktree shows too.
    pub fn only_projects(projects: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            projects: Showing::Only {
                shown: projects.into_iter().collect(),
            },
            worktrees: Showing::default(),
        }
    }

    /// Shows only `worktree` of the Project `project`.
    pub fn only_worktree(project: PathBuf, worktree: PathBuf) -> Self {
        Self {
            projects: Showing::Only {
                shown: [project].into(),
            },
            worktrees: Showing::Only {
                shown: [worktree].into(),
            },
        }
    }

    /// The shown Projects, in Registry order. A Project shows only with at least one shown
    /// Worktree (or none at all in the Registry).
    pub fn shown(&self, registry: &Registry) -> Vec<ShownProject> {
        (registry.projects.iter())
            .filter(|project| self.projects.shows(&project.path))
            .filter_map(|project| {
                let worktrees: Vec<_> = (project.worktrees.iter())
                    .filter(|worktree| self.worktrees.shows(&worktree.path))
                    .map(|worktree| worktree.path.clone())
                    .collect();
                (!worktrees.is_empty() || project.worktrees.is_empty()).then(|| ShownProject {
                    path: project.path.clone(),
                    worktrees,
                })
            })
            .collect()
    }

    /// Hiding the last shown Worktree hides its Project instead, so showing the Project
    /// again brings that Worktree back.
    pub fn hide(&mut self, target: &Hideable, registry: &Registry) {
        match target {
            Hideable::Project(path) => self.projects.hide(path),
            Hideable::Worktree(path) => {
                let Some(project) = registry.owner_of(path) else {
                    return;
                };
                if self.shows_another(project, path) {
                    self.worktrees.hide(path);
                } else {
                    self.worktrees.show(path);
                    self.projects.hide(&project.path);
                }
            }
        }
    }

    /// Showing a Worktree shows its Project; showing a Project none of whose Worktrees
    /// shows shows all of them.
    pub fn show(&mut self, target: &Hideable, registry: &Registry) {
        match target {
            Hideable::Project(path) => {
                self.projects.show(path);
                let Some(project) = registry.find(path) else {
                    return;
                };
                if !(project.worktrees.iter()).any(|w| self.worktrees.shows(&w.path)) {
                    for worktree in &project.worktrees {
                        self.worktrees.show(&worktree.path);
                    }
                }
            }
            Hideable::Worktree(path) => {
                self.worktrees.show(path);
                if let Some(project) = registry.owner_of(path) {
                    self.projects.show(&project.path);
                }
            }
        }
    }

    /// A Project just added from this Window: shown, but for the Worktrees in `hidden`.
    pub fn adopt(&mut self, project: &Path, hidden: &[PathBuf], registry: &Registry) {
        self.show(&Hideable::Project(project.to_owned()), registry);
        for worktree in hidden {
            self.hide(&Hideable::Worktree(worktree.clone()), registry);
        }
    }

    /// Forgets Projects and Worktrees that left the Registry: one coming back is a newcomer.
    pub fn forget_gone(&mut self, registry: &Registry) {
        self.projects.retain(|path| registry.find(path).is_some());
        self.worktrees
            .retain(|path| registry.owner_of(path).is_some());
    }

    fn shows_another(&self, project: &Project, worktree: &Path) -> bool {
        (project.worktrees.iter())
            .any(|other| other.path != worktree && self.worktrees.shows(&other.path))
    }
}
