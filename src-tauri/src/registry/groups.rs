//! Groups and the user's order of the Registry. Every change here keeps three rules: a
//! Project is in at most one Group, a Group's Projects are contiguous in `projects`, and a
//! Group is never empty. The top-level order (rail, Files panel) is `projects` order, each
//! Group standing where its first Project is.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};

use super::project::Registry;
use crate::error::{CoreError, CoreErrorKind, CoreResult};

/// Stable for the Group's life and never given to another Group.
pub type GroupId = u32;

/// A named, ordered set of Projects; its Projects carry its id in `Project.group`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
}

/// One item of the top-level order. A Project in a Group stands for its Group.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TopLevelEntry {
    Project { path: PathBuf },
    Group { id: GroupId },
}

/// Where `registry_move_project` puts a Project.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Destination {
    /// Out of any Group, before the entry `before`, or last when `null`.
    TopLevel { before: Option<TopLevelEntry> },
    /// In Group `id`, before its Project `before`, or last in it when `null`.
    Group {
        id: GroupId,
        before: Option<PathBuf>,
    },
}

impl Registry {
    /// Whether a Group with this id exists.
    pub fn has_group(&self, id: GroupId) -> bool {
        self.groups.iter().any(|group| group.id == id)
    }

    /// Makes a Group of `projects` (at least one), taking them out of any Group they were in.
    /// The Group stands where the first listed Project's top-level entry is (after it, when
    /// that entry is a Group keeping other Projects), the rest following in listed order.
    pub fn create_group(&mut self, name: &str, projects: &[PathBuf]) -> CoreResult<GroupId> {
        let name = group_name(name)?;
        let first = projects
            .first()
            .ok_or_else(|| unknown("a group needs at least one project".into()))?;
        let mut moving: Vec<PathBuf> = Vec::new();
        for path in projects {
            self.index_of(path)?;
            if !moving.contains(path) {
                moving.push(path.clone());
            }
        }
        let anchor = self.entry_span(self.index_of(first)?);
        let at = if self.projects[anchor.start].group.is_some() {
            anchor.end
        } else {
            anchor.start
        };
        // Ids never come back, so a Window that kept a deleted Group open never opens another.
        let id = self.last_group_id + 1;
        self.last_group_id = id;
        self.groups.push(Group { id, name });
        self.place(&moving, Some(id), at);
        Ok(id)
    }

    /// The name is trimmed; `emptyName` when nothing is left.
    pub fn rename_group(&mut self, id: GroupId, name: &str) -> CoreResult<()> {
        let name = group_name(name)?;
        let group = (self.groups.iter_mut())
            .find(|group| group.id == id)
            .ok_or_else(|| unknown_group(id))?;
        group.name = name;
        Ok(())
    }

    /// Its Projects stay where they are, ungrouped.
    pub fn delete_group(&mut self, id: GroupId) -> CoreResult<()> {
        self.group_span(id)?;
        for project in &mut self.projects {
            if project.group == Some(id) {
                project.group = None;
            }
        }
        self.groups.retain(|group| group.id != id);
        Ok(())
    }

    /// Moving out a Group's last Project deletes the Group.
    pub fn move_project(&mut self, project: &Path, to: &Destination) -> CoreResult<()> {
        self.index_of(project)?;
        let (group, at) = match to {
            Destination::TopLevel { before } => (None, self.entry_start(before.as_ref())?),
            Destination::Group { id, before } => {
                let span = self.group_span(*id)?;
                let at = match before {
                    None => span.end,
                    Some(path) => {
                        let at = self.index_of(path)?;
                        if !span.contains(&at) {
                            return Err(unknown(format!(
                                "{} is not in that group",
                                self.projects[at].name
                            )));
                        }
                        at
                    }
                };
                (Some(*id), at)
            }
        };
        self.place(&[project.to_owned()], group, at);
        Ok(())
    }

    /// Moves a whole Group, its Projects in their order, before the entry `before` or last.
    pub fn move_group(&mut self, id: GroupId, before: Option<&TopLevelEntry>) -> CoreResult<()> {
        let span = self.group_span(id)?;
        let moving: Vec<PathBuf> = self.projects[span].iter().map(|p| p.path.clone()).collect();
        let at = self.entry_start(before)?;
        self.place(&moving, Some(id), at);
        Ok(())
    }

    /// Deletes the Groups left without a Project.
    pub(super) fn drop_empty_groups(&mut self) {
        let projects = &self.projects;
        self.groups
            .retain(|group| projects.iter().any(|p| p.group == Some(group.id)));
    }

    /// Takes `moving` out and puts it back, in that order and in `group`, before the first
    /// Project at or after index `at` that is not moving (last when there is none). `at` is
    /// a top-level boundary or inside `group`, so every Group stays contiguous.
    fn place(&mut self, moving: &[PathBuf], group: Option<GroupId>, at: usize) {
        let target = (self.projects[at..].iter())
            .find(|project| !moving.contains(&project.path))
            .map(|project| project.path.clone());
        let mut taken = Vec::with_capacity(moving.len());
        for path in moving {
            let index = self.projects.iter().position(|p| &p.path == path);
            let mut project = self
                .projects
                .remove(index.expect("moving Projects are registered"));
            project.group = group;
            taken.push(project);
        }
        let insert = target.map_or(self.projects.len(), |path| {
            self.projects.iter().position(|p| p.path == path).unwrap()
        });
        self.projects.splice(insert..insert, taken);
        self.drop_empty_groups();
    }

    /// The index of the entry's first Project; the end of the list for `None`.
    fn entry_start(&self, entry: Option<&TopLevelEntry>) -> CoreResult<usize> {
        Ok(match entry {
            None => self.projects.len(),
            Some(TopLevelEntry::Project { path }) => self.entry_span(self.index_of(path)?).start,
            Some(TopLevelEntry::Group { id }) => self.group_span(*id)?.start,
        })
    }

    /// The indices of the top-level entry holding the Project at `index`.
    fn entry_span(&self, index: usize) -> std::ops::Range<usize> {
        match self.projects[index].group {
            Some(id) => self.group_span(id).expect("a Project's Group exists"),
            None => index..index + 1,
        }
    }

    fn group_span(&self, id: GroupId) -> CoreResult<std::ops::Range<usize>> {
        let in_group = |p: &super::Project| p.group == Some(id);
        let start = (self.projects.iter().position(in_group)).ok_or_else(|| unknown_group(id))?;
        let len = self.projects[start..]
            .iter()
            .take_while(|p| in_group(p))
            .count();
        Ok(start..start + len)
    }

    fn index_of(&self, path: &Path) -> CoreResult<usize> {
        (self.projects.iter().position(|p| p.path == path))
            .ok_or_else(|| unknown(format!("{} is not a registered project", path.display())))
    }
}

fn group_name(name: &str) -> CoreResult<String> {
    match name.trim() {
        "" => Err(CoreError::new(
            CoreErrorKind::EmptyName,
            "a group needs a name",
        )),
        name => Ok(name.to_owned()),
    }
}

fn unknown(message: String) -> CoreError {
    CoreError::new(CoreErrorKind::NotRegistered, message)
}

fn unknown_group(id: GroupId) -> CoreError {
    unknown(format!("group {id} does not exist"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Registry of `paths` in order, then a Group made of each of `groups`.
    fn registry(paths: &[&str], groups: &[&[&str]]) -> Registry {
        let mut registry = Registry::default();
        for path in paths {
            registry.add(PathBuf::from(path), Vec::new()).unwrap();
        }
        for members in groups {
            let members: Vec<PathBuf> = members.iter().map(PathBuf::from).collect();
            registry.create_group("g", &members).unwrap();
        }
        registry
    }

    /// The top-level order as `a b [c d]`, a Group's Projects in brackets.
    fn order(registry: &Registry) -> String {
        let mut out = String::new();
        let mut open: Option<GroupId> = None;
        for project in &registry.projects {
            if project.group != open && open.is_some() {
                out.push(']');
            }
            out.push(' ');
            if project.group != open && project.group.is_some() {
                out.push('[');
            }
            open = project.group;
            out.push_str(project.path.to_str().unwrap().trim_start_matches('/'));
        }
        if open.is_some() {
            out.push(']');
        }
        out.trim_start().to_owned()
    }

    fn path(name: &str) -> PathBuf {
        PathBuf::from(format!("/{name}"))
    }

    fn group_of(registry: &Registry, name: &str) -> GroupId {
        registry.find(&path(name)).unwrap().group.unwrap()
    }

    #[test]
    fn a_new_group_stands_where_its_first_project_was_and_gathers_the_rest() {
        let mut r = registry(&["/a", "/b", "/c", "/d"], &[]);
        r.create_group("  work ", &[path("c"), path("a")]).unwrap();
        assert_eq!(order(&r), "b [c a] d");
        assert_eq!(
            r.groups,
            [Group {
                id: 1,
                name: "work".into()
            }]
        );
    }

    #[test]
    fn a_new_group_from_a_grouped_project_goes_after_that_group_or_replaces_it_when_emptied() {
        let mut r = registry(&["/a", "/b", "/c", "/d"], &[&["/a", "/b"]]);
        r.create_group("new", &[path("b"), path("d")]).unwrap();
        assert_eq!(order(&r), "[a] [b d] c");

        let mut r = registry(&["/a", "/b", "/c"], &[&["/b"]]);
        r.create_group("new", &[path("b"), path("c")]).unwrap();
        assert_eq!(order(&r), "a [b c]");
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.groups[0].name, "new");
    }

    #[test]
    fn a_deleted_groups_id_is_never_given_again() {
        let mut r = registry(&["/a", "/b"], &[]);
        let first = r.create_group("one", &[path("a")]).unwrap();
        r.delete_group(first).unwrap();
        let second = r.create_group("two", &[path("b")]).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn a_group_needs_a_name_and_a_registered_project() {
        let mut r = registry(&["/a"], &[]);
        let before = r.clone();
        let kind = |e: CoreError| e.kind;
        assert!(matches!(
            r.create_group(" ", &[path("a")]).map_err(kind),
            Err(CoreErrorKind::EmptyName)
        ));
        assert!(matches!(
            r.create_group("g", &[]).map_err(kind),
            Err(CoreErrorKind::NotRegistered)
        ));
        assert!(matches!(
            r.create_group("g", &[path("a"), path("zz")]).map_err(kind),
            Err(CoreErrorKind::NotRegistered)
        ));
        assert_eq!(r, before);
    }

    #[test]
    fn renaming_trims_and_refuses_a_blank_name() {
        let mut r = registry(&["/a"], &[&["/a"]]);
        r.rename_group(1, " docs ").unwrap();
        assert_eq!(r.groups[0].name, "docs");
        assert!(r.rename_group(1, "\t").is_err());
        assert!(r.rename_group(9, "x").is_err());
        assert_eq!(r.groups[0].name, "docs");
    }

    #[test]
    fn deleting_a_group_ungroups_its_projects_in_place() {
        let mut r = registry(&["/a", "/b", "/c"], &[&["/b", "/c"]]);
        r.delete_group(1).unwrap();
        assert_eq!(order(&r), "a b c");
        assert!(r.groups.is_empty());
    }

    #[test]
    fn moving_a_project_into_out_of_and_within_a_group() {
        let mut r = registry(&["/a", "/b", "/c", "/d"], &[&["/b", "/c"]]);
        let g = group_of(&r, "b");

        let into = Destination::Group {
            id: g,
            before: Some(path("c")),
        };
        r.move_project(&path("d"), &into).unwrap();
        assert_eq!(order(&r), "a [b d c]");

        let last = Destination::Group {
            id: g,
            before: None,
        };
        r.move_project(&path("b"), &last).unwrap();
        assert_eq!(order(&r), "a [d c b]");

        let before_group = Destination::TopLevel {
            before: Some(TopLevelEntry::Group { id: g }),
        };
        r.move_project(&path("d"), &before_group).unwrap();
        assert_eq!(order(&r), "a d [c b]");

        let end = Destination::TopLevel { before: None };
        r.move_project(&path("a"), &end).unwrap();
        assert_eq!(order(&r), "d [c b] a");
    }

    #[test]
    fn a_grouped_project_named_as_a_top_level_entry_stands_for_its_group() {
        let mut r = registry(&["/a", "/b", "/c"], &[&["/a", "/b"]]);
        let before_b = Destination::TopLevel {
            before: Some(TopLevelEntry::Project { path: path("b") }),
        };
        r.move_project(&path("c"), &before_b).unwrap();
        assert_eq!(order(&r), "c [a b]");
    }

    #[test]
    fn moving_out_the_last_project_of_a_group_deletes_it() {
        let mut r = registry(&["/a", "/b"], &[&["/b"]]);
        let g = group_of(&r, "b");
        let before_itself = Destination::TopLevel {
            before: Some(TopLevelEntry::Group { id: g }),
        };
        r.move_project(&path("b"), &before_itself).unwrap();
        assert_eq!(order(&r), "a b");
        assert!(r.groups.is_empty());
    }

    #[test]
    fn a_move_inside_a_group_refuses_a_project_of_another() {
        let mut r = registry(&["/a", "/b", "/c"], &[&["/a"]]);
        let before = r.clone();
        let wrong = Destination::Group {
            id: 1,
            before: Some(path("c")),
        };
        assert!(r.move_project(&path("b"), &wrong).is_err());
        assert_eq!(r, before);
    }

    #[test]
    fn moving_a_group_keeps_its_projects_together_in_order() {
        let mut r = registry(&["/a", "/b", "/c", "/d"], &[&["/c", "/d"]]);
        let g = group_of(&r, "c");
        r.move_group(g, Some(&TopLevelEntry::Project { path: path("a") }))
            .unwrap();
        assert_eq!(order(&r), "[c d] a b");
        r.move_group(g, None).unwrap();
        assert_eq!(order(&r), "a b [c d]");
        r.move_group(g, Some(&TopLevelEntry::Group { id: g }))
            .unwrap();
        assert_eq!(order(&r), "a b [c d]");
    }

    #[test]
    fn removing_a_project_drops_it_from_its_group_and_an_emptied_group_goes() {
        let mut r = registry(&["/a", "/b", "/c"], &[&["/a", "/b"], &["/c"]]);
        r.remove(&path("c"));
        r.remove(&path("a"));
        assert_eq!(order(&r), "[b]");
        assert_eq!(r.groups.len(), 1);
    }

    #[test]
    fn an_old_registry_file_loads_ungrouped_in_its_order() {
        let r: Registry = serde_json::from_value(serde_json::json!({
            "projects": [
                { "path": "/b", "name": "b", "colour": 1, "worktrees": [], "missing": false },
                { "path": "/a", "name": "a", "colour": 2, "worktrees": [], "missing": false },
            ],
            "revision": 4,
        }))
        .unwrap();
        assert_eq!(order(&r), "b a");
        assert!(r.groups.is_empty());
    }
}
