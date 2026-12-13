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

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = "/code/web";
    const WEB_FEAT: &str = "/code/web-feat";
    const API: &str = "/code/api-server";

    /// `projects`: each Project path with its Worktree paths, the first one its Main.
    fn registry(projects: &[(&str, &[&str])]) -> Registry {
        let mut registry = Registry::default();
        for (path, worktrees) in projects {
            let worktrees = (worktrees.iter().enumerate())
                .map(|(i, worktree)| {
                    serde_json::from_value(serde_json::json!({
                        "path": worktree,
                        "head": { "kind": "branch", "name": "main" },
                        "locked": false,
                        "main": i == 0,
                    }))
                    .unwrap()
                })
                .collect();
            registry.add(path.into(), worktrees).unwrap();
        }
        registry
    }

    /// web (Main and web-feat) and api-server.
    fn before() -> Registry {
        registry(&[(WEB, &[WEB, WEB_FEAT]), (API, &[API])])
    }

    /// `before`, then a Worktree web-fix detected and a Project docs registered.
    fn after() -> Registry {
        registry(&[
            (WEB, &[WEB, WEB_FEAT, "/code/web-fix"]),
            (API, &[API]),
            ("/code/docs", &["/code/docs"]),
        ])
    }

    /// Each shown Project's path with its shown Worktrees' paths.
    fn shown(visibility: &Visibility, registry: &Registry) -> Vec<(String, Vec<String>)> {
        let text = |path: &PathBuf| path.to_str().unwrap().to_owned();
        (visibility.shown(registry).iter())
            .map(|project| {
                (
                    text(&project.path),
                    project.worktrees.iter().map(text).collect(),
                )
            })
            .collect()
    }

    fn of(project: &str, worktrees: &[&str]) -> (String, Vec<String>) {
        let worktrees = worktrees.iter().map(|w| w.to_string()).collect();
        (project.to_owned(), worktrees)
    }

    fn project(path: &str) -> Hideable {
        Hideable::Project(path.into())
    }

    fn worktree(path: &str) -> Hideable {
        Hideable::Worktree(path.into())
    }

    #[test]
    fn each_opening_shows_its_projects_and_worktrees_and_newcomers_show_only_under_all() {
        let everything = Visibility::default();
        assert_eq!(
            shown(&everything, &after()),
            [
                of(WEB, &[WEB, WEB_FEAT, "/code/web-fix"]),
                of(API, &[API]),
                of("/code/docs", &["/code/docs"]),
            ]
        );

        let this_project = Visibility::only_projects([PathBuf::from(WEB)]);
        assert_eq!(shown(&this_project, &before()), [of(WEB, &[WEB, WEB_FEAT])]);
        assert_eq!(
            shown(&this_project, &after()),
            [of(WEB, &[WEB, WEB_FEAT, "/code/web-fix"])]
        );

        let group = Visibility::only_projects([PathBuf::from(API), WEB.into()]);
        assert_eq!(
            shown(&group, &after()),
            [of(WEB, &[WEB, WEB_FEAT, "/code/web-fix"]), of(API, &[API])]
        );

        let this_worktree = Visibility::only_worktree(WEB.into(), WEB_FEAT.into());
        assert_eq!(shown(&this_worktree, &after()), [of(WEB, &[WEB_FEAT])]);
    }

    #[test]
    fn hiding_the_last_shown_worktree_hides_its_project_and_showing_the_project_brings_it_back() {
        let registry = before();
        let mut everything = Visibility::default();
        everything.hide(&worktree(WEB_FEAT), &registry);
        assert_eq!(
            shown(&everything, &registry),
            [of(WEB, &[WEB]), of(API, &[API])]
        );
        everything.hide(&worktree(WEB), &registry);
        assert_eq!(shown(&everything, &registry), [of(API, &[API])]);
        everything.show(&project(WEB), &registry);
        assert_eq!(
            shown(&everything, &registry),
            [of(WEB, &[WEB]), of(API, &[API])]
        );

        let mut this_worktree = Visibility::only_worktree(WEB.into(), WEB_FEAT.into());
        this_worktree.hide(&worktree(WEB_FEAT), &registry);
        assert_eq!(shown(&this_worktree, &registry), []);
        this_worktree.show(&project(WEB), &registry);
        assert_eq!(shown(&this_worktree, &registry), [of(WEB, &[WEB_FEAT])]);
    }

    #[test]
    fn showing_a_worktree_shows_its_project_and_a_project_with_none_shown_shows_them_all() {
        let registry = before();
        let mut everything = Visibility::default();
        everything.hide(&project(API), &registry);
        everything.show(&worktree(API), &registry);
        assert_eq!(
            shown(&everything, &registry),
            [of(WEB, &[WEB, WEB_FEAT]), of(API, &[API])]
        );

        let mut this_worktree = Visibility::only_worktree(API.into(), API.into());
        this_worktree.show(&project(WEB), &registry);
        assert_eq!(
            shown(&this_worktree, &registry),
            [of(WEB, &[WEB, WEB_FEAT]), of(API, &[API])]
        );
    }

    #[test]
    fn a_project_added_from_a_window_shows_there_without_its_unticked_worktrees() {
        let registry = before();
        let mut this_project = Visibility::only_projects([PathBuf::from(API)]);
        this_project.adopt(Path::new(WEB), &[WEB_FEAT.into()], &registry);
        assert_eq!(
            shown(&this_project, &registry),
            [of(WEB, &[WEB]), of(API, &[API])]
        );

        let mut everything = Visibility::default();
        everything.adopt(Path::new(WEB), &[WEB_FEAT.into()], &registry);
        assert_eq!(
            shown(&everything, &registry),
            [of(WEB, &[WEB]), of(API, &[API])]
        );
    }
}
