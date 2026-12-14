//! The Files panel's state in a Window view: where it is, its Pinned worktrees and Recent
//! worktrees, and which Groups are open.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use super::visibility::ShownProject;
use crate::registry::{GroupId, Registry};

/// Most Recent worktrees a sidebar keeps.
const MOST_RECENTS: usize = 8;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Sidebar {
    /// Where the Files panel is; `projects` once what it names is hidden or leaves the
    /// Registry.
    pub place: Place,
    /// Pinned worktrees, in the user's order.
    pub pins: Vec<PathBuf>,
    /// Recent worktrees, newest first: at most 8, none of them pinned.
    pub recents: Vec<PathBuf>,
    /// The Groups shown open, in the rail and the Files panel alike.
    pub open_groups: BTreeSet<GroupId>,
}

/// Where the Files panel is: the Projects, one Project's Worktrees, or one Worktree's tree.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Place {
    #[default]
    Projects,
    Project {
        path: PathBuf,
    },
    Worktree {
        path: PathBuf,
    },
}

impl Place {
    /// Whether a Window showing `shown` shows this place.
    pub fn shown_in(&self, shown: &[ShownProject]) -> bool {
        match self {
            Self::Projects => true,
            Self::Project { path } => shown.iter().any(|project| &project.path == path),
            Self::Worktree { path } => shown.iter().any(|project| project.worktrees.contains(path)),
        }
    }
}

impl Sidebar {
    /// Goes to `place`; a Worktree goes first in the recents. Does not check that the Window
    /// shows it: `forget_gone` does.
    pub fn go(&mut self, place: Place) {
        if let Place::Worktree { path } = &place {
            self.record(path);
        }
        self.place = place;
    }

    /// Pins `worktree` last (taking it out of the recents), or unpins it.
    pub fn pin(&mut self, worktree: PathBuf, pinned: bool) {
        if !pinned {
            self.pins.retain(|pin| *pin != worktree);
            return;
        }
        self.recents.retain(|recent| *recent != worktree);
        if !self.pins.contains(&worktree) {
            self.pins.push(worktree);
        }
    }

    pub fn open_group(&mut self, id: GroupId, open: bool) {
        if open {
            self.open_groups.insert(id);
        } else {
            self.open_groups.remove(&id);
        }
    }

    /// Drops the pins, recents and open Groups `registry` no longer has, and goes back to
    /// the Projects when `shown` leaves the place out. A hidden Worktree keeps its pin.
    pub fn forget_gone(&mut self, registry: &Registry, shown: &[ShownProject]) {
        let registered = |worktree: &PathBuf| registry.owner_of(worktree).is_some();
        self.pins.retain(registered);
        self.recents.retain(registered);
        (self.open_groups).retain(|id| registry.groups.iter().any(|group| group.id == *id));
        if !self.place.shown_in(shown) {
            self.place = Place::Projects;
        }
    }

    fn record(&mut self, worktree: &Path) {
        if self.pins.iter().any(|pin| pin == worktree) {
            return;
        }
        self.recents.retain(|recent| recent != worktree);
        self.recents.insert(0, worktree.to_owned());
        self.recents.truncate(MOST_RECENTS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worktree(n: usize) -> PathBuf {
        format!("/code/w{n}").into()
    }

    fn go_to(sidebar: &mut Sidebar, n: usize) {
        sidebar.go(Place::Worktree { path: worktree(n) });
    }

    #[test]
    fn going_to_a_worktree_puts_it_first_in_at_most_eight_recents() {
        let mut sidebar = Sidebar::default();
        for n in 0..10 {
            go_to(&mut sidebar, n);
        }
        go_to(&mut sidebar, 5);
        sidebar.go(Place::Project {
            path: "/code/app".into(),
        });

        let expected: Vec<PathBuf> = [5, 9, 8, 7, 6, 4, 3, 2].map(worktree).into();
        assert_eq!(sidebar.recents, expected);
        assert_eq!(
            sidebar.place,
            Place::Project {
                path: "/code/app".into()
            }
        );
    }

    #[test]
    fn a_pinned_worktree_is_never_also_a_recent_one() {
        let mut sidebar = Sidebar::default();
        go_to(&mut sidebar, 1);
        go_to(&mut sidebar, 2);
        sidebar.pin(worktree(1), true);
        sidebar.pin(worktree(3), true);
        sidebar.pin(worktree(1), true);
        go_to(&mut sidebar, 1);
        assert_eq!(sidebar.pins, [worktree(1), worktree(3)]);
        assert_eq!(sidebar.recents, [worktree(2)]);
        assert_eq!(sidebar.place, Place::Worktree { path: worktree(1) });

        sidebar.pin(worktree(1), false);
        assert_eq!(sidebar.pins, [worktree(3)]);
    }

    #[test]
    fn what_left_the_registry_is_forgotten_and_a_place_not_shown_falls_back_to_projects() {
        let mut registry = Registry::of(&[
            ("/code/app", &["/code/app", "/code/app-feat"]),
            ("/code/api", &["/code/api"]),
        ]);
        let kept = registry
            .create_group("Work", &["/code/api".into()])
            .unwrap();
        let mut sidebar = Sidebar::default();
        for path in ["/code/app-feat", "/code/gone", "/code/api"] {
            sidebar.go(Place::Worktree { path: path.into() });
        }
        sidebar.pin("/code/gone-too".into(), true);
        sidebar.pin("/code/app-feat".into(), true);
        sidebar.open_group(kept, true);
        sidebar.open_group(kept + 1, true);
        // app-feat is hidden: only the Main worktrees show.
        let shown = [
            ShownProject {
                path: "/code/app".into(),
                worktrees: vec!["/code/app".into()],
            },
            ShownProject {
                path: "/code/api".into(),
                worktrees: vec!["/code/api".into()],
            },
        ];

        sidebar.forget_gone(&registry, &shown);
        assert_eq!(sidebar.pins, [PathBuf::from("/code/app-feat")]);
        assert_eq!(sidebar.recents, [PathBuf::from("/code/api")]);
        assert_eq!(sidebar.open_groups, [kept].into());
        assert_eq!(
            sidebar.place,
            Place::Worktree {
                path: "/code/api".into()
            }
        );

        sidebar.go(Place::Worktree {
            path: "/code/app-feat".into(),
        });
        sidebar.forget_gone(&registry, &shown);
        assert_eq!(sidebar.place, Place::Projects);

        sidebar.go(Place::Project {
            path: "/code/app".into(),
        });
        registry.remove(Path::new("/code/app"));
        sidebar.forget_gone(&registry, &shown[1..]);
        assert_eq!(sidebar.place, Place::Projects);
        assert!(sidebar.pins.is_empty());
    }
}
