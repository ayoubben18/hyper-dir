use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use tauri_specta::Event;

use crate::store::Persisted;

/// What one Window shows.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowView {
    /// The file's revision at this view's last change; the UI drops any payload older than
    /// the one it holds.
    pub revision: u32,
    /// By Project path: what the Files tree has expanded in it.
    pub projects: BTreeMap<PathBuf, ExpandedProject>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct ExpandedProject {
    /// The Project's row is expanded. Collapsing a row keeps what is expanded under it.
    pub open: bool,
    /// By Worktree path: its expanded folders, relative; `""` is the Worktree's own row.
    pub folders: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

/// Emitted only to the Window whose view changed, after it is saved.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct WindowViewChanged(pub WindowView);

impl WindowView {
    /// Every (Project, Worktree) with folder entries.
    pub fn worktrees(&self) -> impl Iterator<Item = (PathBuf, PathBuf)> + '_ {
        self.projects.iter().flat_map(|(project, expanded)| {
            (expanded.folders.keys()).map(|worktree| (project.clone(), worktree.clone()))
        })
    }

    pub fn folders(&self, project: &Path, worktree: &Path) -> impl Iterator<Item = &PathBuf> {
        self.projects
            .get(project)
            .and_then(|expanded| expanded.folders.get(worktree))
            .into_iter()
            .flatten()
    }
}

/// `window-views.json`: every Window's view, by Window label.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowViews {
    views: BTreeMap<String, WindowView>,
    revision: u32,
}

impl Persisted for WindowViews {
    fn revision_mut(&mut self) -> &mut u32 {
        &mut self.revision
    }
}

impl WindowViews {
    /// An empty view for a label never seen.
    pub fn view(&self, label: &str) -> WindowView {
        self.views.get(label).cloned().unwrap_or_default()
    }

    /// Call inside `Store::update`, which then bumps the file's revision to the one the view
    /// takes here.
    pub fn change(&mut self, label: &str, change: impl FnOnce(&mut WindowView)) {
        let revision = self.revision + 1;
        let view = self.views.entry(label.to_owned()).or_default();
        change(view);
        view.revision = revision;
    }

    pub fn holds_any(&self, matches: impl Fn(&Path) -> bool) -> bool {
        (self.views.values()).any(|view| view.projects.keys().any(|p| matches(p)))
    }

    /// Drops the Projects `matches` picks from every view, inside `Store::update`. Returns
    /// each changed view with its label and the Worktrees it no longer holds.
    pub fn drop_projects(
        &mut self,
        matches: impl Fn(&Path) -> bool,
    ) -> Vec<(String, WindowView, Vec<PathBuf>)> {
        let revision = self.revision + 1;
        let mut dropped = Vec::new();
        for (label, view) in &mut self.views {
            let (gone, kept) = std::mem::take(&mut view.projects)
                .into_iter()
                .partition::<BTreeMap<_, _>, _>(|(project, _)| matches(project));
            view.projects = kept;
            if gone.is_empty() {
                continue;
            }
            view.revision = revision;
            let worktrees = (gone.into_values())
                .flat_map(|expanded| expanded.folders.into_keys())
                .collect();
            dropped.push((label.clone(), view.clone(), worktrees));
        }
        dropped
    }
}
