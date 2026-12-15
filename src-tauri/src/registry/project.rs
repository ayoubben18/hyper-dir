use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use super::groups::{Group, GroupId};
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::git::Worktree;
use crate::store::Persisted;

/// The identity colours `--p1`…`--p6`.
const COLOURS: u8 = 6;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Registry {
    /// In the user's order, a Group's Projects together; a new Project comes last.
    pub projects: Vec<Project>,
    /// In no particular order: the top-level order places each Group at its first Project.
    pub groups: Vec<Group>,
    /// The highest Group id ever given, so a deleted Group's id is never reused.
    pub last_group_id: GroupId,
    /// Increments on every save; the UI drops any payload older than the one it holds.
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// The canonical Main worktree path: the Project's identity.
    pub path: PathBuf,
    /// The folder name, or `parent/folder` while another Project has the same folder name.
    pub name: String,
    /// Identity colour slot 1–6; the UI shows slot N as `var(--pN)`.
    pub colour: u8,
    /// As git last reported them; kept while the folder is missing or git fails.
    pub worktrees: Vec<Worktree>,
    /// The folder was gone at the last refresh.
    pub missing: bool,
    /// The Group it is in, if any.
    #[serde(default)]
    pub group: Option<GroupId>,
}

/// What a refresh learned about one Project. A Project whose refresh failed has none.
#[derive(Debug, Clone)]
pub enum Refreshed {
    Worktrees(Vec<Worktree>),
    Missing,
}

impl Persisted for Registry {
    fn revision_mut(&mut self) -> &mut u32 {
        &mut self.revision
    }
}

impl Registry {
    /// A Registry of `(project, worktrees)`, each Worktree on branch `main`, the first the
    /// Main worktree.
    #[cfg(test)]
    pub fn of(projects: &[(&str, &[&str])]) -> Registry {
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

    pub fn find(&self, path: &Path) -> Option<&Project> {
        self.projects.iter().find(|project| project.path == path)
    }

    /// The Project that has `worktree` among its Worktrees.
    pub fn owner_of(&self, worktree: &Path) -> Option<&Project> {
        self.projects
            .iter()
            .find(|project| project.worktrees.iter().any(|w| w.path == worktree))
    }

    /// The name the Project at `path` has, or would have once added.
    pub fn name_for(&self, path: &Path) -> String {
        if let Some(project) = self.find(path) {
            return project.name.clone();
        }
        let mut paths: Vec<&Path> = self.projects.iter().map(|p| p.path.as_path()).collect();
        paths.push(path);
        names(&paths).pop().unwrap_or_default()
    }

    /// `alreadyRegistered`, naming the Project, when `path` is one already.
    pub fn ensure_new(&self, path: &Path) -> CoreResult<()> {
        match self.find(path) {
            Some(existing) => Err(CoreError::new(
                CoreErrorKind::AlreadyRegistered,
                format!("{} is already registered", existing.name),
            )),
            None => Ok(()),
        }
    }

    /// Appends a Project with the next identity colour. Fails as `ensure_new`.
    pub fn add(&mut self, path: PathBuf, worktrees: Vec<Worktree>) -> CoreResult<()> {
        self.ensure_new(&path)?;
        let colour = self
            .projects
            .last()
            .map_or(1, |last| last.colour % COLOURS + 1);
        self.projects.push(Project {
            path,
            name: String::new(),
            colour,
            worktrees,
            missing: false,
            group: None,
        });
        self.rename();
        Ok(())
    }

    /// A Group left without a Project goes too.
    pub fn remove(&mut self, path: &Path) {
        self.projects.retain(|project| project.path != path);
        self.drop_empty_groups();
        self.rename();
    }

    /// Projects added or removed since the refresh started are left as they are.
    pub fn apply(&mut self, refreshed: &HashMap<PathBuf, Refreshed>) {
        for project in &mut self.projects {
            match refreshed.get(&project.path) {
                Some(Refreshed::Worktrees(worktrees)) => {
                    project.worktrees = worktrees.clone();
                    project.missing = false;
                }
                Some(Refreshed::Missing) => project.missing = true,
                None => {}
            }
        }
    }

    fn rename(&mut self) {
        let paths: Vec<&Path> = self.projects.iter().map(|p| p.path.as_path()).collect();
        let names = names(&paths);
        for (project, name) in self.projects.iter_mut().zip(names) {
            project.name = name;
        }
    }
}

fn names(paths: &[&Path]) -> Vec<String> {
    paths
        .iter()
        .map(|path| {
            let folder = folder_name(path);
            let shared = paths.iter().filter(|other| folder_name(other) == folder);
            if shared.count() == 1 {
                return folder;
            }
            match path.parent() {
                Some(parent) => format!("{}/{folder}", folder_name(parent)),
                None => folder,
            }
        })
        .collect()
}

fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry_of(paths: &[&str]) -> Registry {
        let mut registry = Registry::default();
        for path in paths {
            registry.add(PathBuf::from(path), Vec::new()).unwrap();
        }
        registry
    }

    fn names_of(registry: &Registry) -> Vec<&str> {
        registry.projects.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn colliding_folder_names_show_their_parent_until_one_is_removed() {
        let mut registry = registry_of(&["/code/client/web", "/code/api", "/code/server/web"]);
        assert_eq!(names_of(&registry), ["client/web", "api", "server/web"]);

        registry.remove(Path::new("/code/client/web"));
        assert_eq!(names_of(&registry), ["api", "web"]);
    }

    #[test]
    fn colours_follow_the_last_project_and_cycle_after_six() {
        let registry = registry_of(&["/a", "/b", "/c", "/d", "/e", "/f", "/g"]);
        let colours: Vec<u8> = registry.projects.iter().map(|p| p.colour).collect();
        assert_eq!(colours, [1, 2, 3, 4, 5, 6, 1]);
    }

    #[test]
    fn adding_a_registered_path_is_refused_naming_the_project_and_changes_nothing() {
        let mut registry = registry_of(&["/code/client/web", "/code/server/web"]);
        let before = registry.clone();

        let error = registry
            .add(PathBuf::from("/code/server/web"), Vec::new())
            .unwrap_err();

        assert!(matches!(error.kind, CoreErrorKind::AlreadyRegistered));
        assert_eq!(error.message, "server/web is already registered");
        assert_eq!(registry, before);
    }

    #[test]
    fn a_refresh_marks_a_gone_folder_missing_until_it_returns_and_leaves_failed_projects_alone() {
        let worktree = |path: &str| -> Worktree {
            serde_json::from_value(serde_json::json!({
                "path": path,
                "head": { "kind": "branch", "name": "main" },
                "locked": false,
                "main": path == "/code/app" || path == "/code/api",
            }))
            .unwrap()
        };
        let mut registry = Registry::default();
        registry
            .add("/code/app".into(), vec![worktree("/code/app")])
            .unwrap();
        registry
            .add("/code/api".into(), vec![worktree("/code/api")])
            .unwrap();
        let api_before = registry.projects[1].clone();

        // The api's refresh failed, so it has no answer and stays as it was.
        registry.apply(&HashMap::from([("/code/app".into(), Refreshed::Missing)]));
        assert!(registry.projects[0].missing);
        assert_eq!(registry.projects[0].worktrees, [worktree("/code/app")]);
        assert_eq!(registry.projects[1], api_before);

        let back = vec![worktree("/code/app"), worktree("/code/app-feat")];
        registry.apply(&HashMap::from([(
            "/code/app".into(),
            Refreshed::Worktrees(back.clone()),
        )]));
        assert!(!registry.projects[0].missing);
        assert_eq!(registry.projects[0].worktrees, back);
        assert_eq!(registry.projects[1], api_before);
    }
}
