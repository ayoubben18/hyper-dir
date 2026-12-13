use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use tauri_specta::Event;

use crate::store::Persisted;

/// What one Window shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowView {
    /// The file's revision at this view's last change; the UI drops any payload older than
    /// the one it holds.
    pub revision: u32,
    /// By Project path: what the Files tree has expanded in it.
    pub projects: BTreeMap<PathBuf, ExpandedProject>,
    /// In titlebar order; one per (Worktree, path), at most one of them the Preview tab.
    pub tabs: Vec<Tab>,
    /// One to three, left to right; each Tab shows in at most one.
    pub splits: Vec<Split>,
    /// Index into `splits`.
    pub focused: u32,
    pub git: GitPanel,
}

impl Default for WindowView {
    fn default() -> Self {
        Self {
            revision: 0,
            projects: BTreeMap::new(),
            tabs: Vec::new(),
            splits: vec![Split::default()],
            focused: 0,
            git: GitPanel::default(),
        }
    }
}

/// The Git panel of one Window.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct GitPanel {
    pub open: bool,
    /// The Worktree it shows: the last one picked, or the focused Split's once focus moves
    /// to another Tab. Unset until then, and once the Worktree leaves the Registry.
    pub worktree: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    /// The Project's Main worktree: the Tab closes when the Project leaves the Registry.
    pub project: PathBuf,
    pub file: TabFile,
    /// The Preview tab: the next single click in the tree replaces it.
    pub preview: bool,
}

/// Which file a Tab reads; also how a Split names the Tab it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TabFile {
    pub worktree: PathBuf,
    /// Relative to the Worktree, symlinks resolved.
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Split {
    /// Unset: an empty Split, offering the Tabs no Split shows.
    pub tab: Option<TabFile>,
    /// The first line in view, from 1.
    pub top: u32,
    /// The line the last open asked for (from 1), marked until another file shows here.
    pub line: Option<u32>,
    /// How a Markdown file shows; back to `rendered` when another file shows here.
    pub mode: SplitMode,
}

impl Default for Split {
    fn default() -> Self {
        Self {
            tab: None,
            top: 1,
            line: None,
            mode: SplitMode::Rendered,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SplitMode {
    #[default]
    Rendered,
    /// The text, as code.
    Source,
}

/// Where `window_view_open` shows a file.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpenTarget {
    pub worktree: PathBuf,
    pub path: PathBuf,
    /// From 1: scrolled to and marked.
    pub line: Option<u32>,
    #[serde(rename = "where")]
    pub place: Place,
    /// Keep the Tab; otherwise a new Tab is the Preview tab, replacing the old one.
    pub keep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    /// The focused Split.
    Here,
    /// A new Split right of the focused one, or the next Split when three are open.
    Beside,
}

/// Most Splits a Window view holds.
const SPLITS: usize = 3;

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
    /// Every (Project, Worktree) with expanded folders or Tabs.
    pub fn worktrees(&self) -> BTreeSet<(PathBuf, PathBuf)> {
        let folders = self.projects.iter().flat_map(|(project, expanded)| {
            (expanded.folders.keys()).map(|worktree| (project.clone(), worktree.clone()))
        });
        let tabs = (self.tabs.iter()).map(|tab| (tab.project.clone(), tab.file.worktree.clone()));
        folders.chain(tabs).collect()
    }

    /// The expanded folders (without the Worktree's own row) and the Tabs' files of
    /// `worktree`: the paths that become Followed paths when git ignores them.
    pub fn read_paths(&self, project: &Path, worktree: &Path) -> Vec<PathBuf> {
        let folders = (self.projects.get(project))
            .and_then(|expanded| expanded.folders.get(worktree))
            .into_iter()
            .flatten()
            .filter(|folder| !folder.as_os_str().is_empty());
        let files = (self.tabs.iter())
            .filter(|tab| tab.file.worktree == worktree)
            .map(|tab| &tab.file.path);
        folders.chain(files).cloned().collect()
    }

    /// Shows `target` (confined to `project`): in the Split already showing its Tab, which
    /// takes focus, else in the Split `target.place` picks. A new Tab that is not kept
    /// replaces the Preview tab.
    pub fn open(&mut self, project: PathBuf, target: OpenTarget) {
        let file = TabFile {
            worktree: target.worktree,
            path: target.path,
        };
        match self.tabs.iter_mut().position(|tab| tab.file == file) {
            Some(found) => self.tabs[found].preview &= !target.keep,
            None => {
                let tab = Tab {
                    project,
                    file: file.clone(),
                    preview: !target.keep,
                };
                match self.tabs.iter().position(|tab| tab.preview) {
                    Some(preview) if !target.keep => {
                        let replaced = std::mem::replace(&mut self.tabs[preview], tab);
                        self.unshow(&replaced.file);
                    }
                    _ => self.tabs.push(tab),
                }
            }
        }
        let focused = self.focused as usize;
        let split = match self.showing(&file) {
            Some(split) => split,
            None if target.place == Place::Beside && self.splits.len() < SPLITS => {
                self.splits.insert(focused + 1, Split::default());
                focused + 1
            }
            None if target.place == Place::Beside => (focused + 1) % self.splits.len(),
            None => focused,
        };
        self.focused = split as u32;
        let shown = &mut self.splits[split];
        if shown.tab.as_ref() != Some(&file) {
            *shown = Split {
                tab: Some(file),
                ..Split::default()
            };
        }
        if let Some(line) = target.line {
            shown.top = line;
            shown.line = Some(line);
        }
    }

    pub fn keep(&mut self, file: &TabFile) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| &tab.file == file) {
            tab.preview = false;
        }
    }

    /// Closes the Tab and, when more than one Split is open, the Split showing it.
    pub fn close_tab(&mut self, file: &TabFile) {
        self.tabs.retain(|tab| &tab.file != file);
        match self.showing(file) {
            Some(split) if self.splits.len() > 1 => self.close_split(split),
            _ => self.unshow(file),
        }
    }

    /// Adds an empty Split right of the focused one and focuses it; none past three.
    pub fn split(&mut self) {
        if self.splits.len() < SPLITS {
            self.focused += 1;
            self.splits.insert(self.focused as usize, Split::default());
        }
    }

    /// The last Split never closes.
    pub fn close_split(&mut self, split: usize) {
        if self.splits.len() < 2 || split >= self.splits.len() {
            return;
        }
        self.splits.remove(split);
        let focused = self.focused as usize;
        if focused > split || focused == self.splits.len() {
            self.focused -= 1;
        }
    }

    pub fn focus(&mut self, split: usize) {
        if split < self.splits.len() {
            self.focused = split as u32;
        }
    }

    pub fn scrolled(&mut self, split: usize, top: u32) {
        if let Some(split) = self.splits.get_mut(split) {
            split.top = top;
        }
    }

    pub fn set_mode(&mut self, split: usize, mode: SplitMode) {
        if let Some(split) = self.splits.get_mut(split) {
            split.mode = mode;
        }
    }

    /// The Tab the focused Split shows.
    fn focused_tab(&self) -> Option<&TabFile> {
        (self.splits.get(self.focused as usize)).and_then(|split| split.tab.as_ref())
    }

    fn showing(&self, file: &TabFile) -> Option<usize> {
        (self.splits.iter()).position(|split| split.tab.as_ref() == Some(file))
    }

    fn unshow(&mut self, file: &TabFile) {
        if let Some(split) = self.showing(file) {
            self.splits[split] = Split::default();
        }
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
        let focused = view.focused_tab().cloned();
        change(view);
        // The Git panel follows focus to another Tab.
        if let Some(now) = view.focused_tab()
            && focused.as_ref() != Some(now)
        {
            view.git.worktree = Some(now.worktree.clone());
        }
        view.revision = revision;
    }

    /// Whether any view holds a Project `removed` picks, or shows a Worktree `gone` picks in
    /// its Git panel.
    pub fn holds_any(&self, removed: impl Fn(&Path) -> bool, gone: impl Fn(&Path) -> bool) -> bool {
        (self.views.values()).any(|view| {
            view.projects.keys().any(|p| removed(p))
                || view.tabs.iter().any(|t| removed(&t.project))
                || view.git.worktree.as_deref().is_some_and(&gone)
        })
    }

    /// Drops the Projects `removed` picks from every view, and lets go of a Git panel
    /// Worktree `gone` picks, inside `Store::update`. Returns each changed view with its
    /// label and the Worktrees it no longer holds.
    pub fn forget(
        &mut self,
        removed: impl Fn(&Path) -> bool,
        gone: impl Fn(&Path) -> bool,
    ) -> Vec<(String, WindowView, BTreeSet<PathBuf>)> {
        let revision = self.revision + 1;
        let mut dropped = Vec::new();
        for (label, view) in &mut self.views {
            let (left, kept) = std::mem::take(&mut view.projects)
                .into_iter()
                .partition::<BTreeMap<_, _>, _>(|(project, _)| removed(project));
            view.projects = kept;
            let (closed, tabs) = std::mem::take(&mut view.tabs)
                .into_iter()
                .partition::<Vec<_>, _>(|tab| removed(&tab.project));
            view.tabs = tabs;
            let let_go = view.git.worktree.as_deref().is_some_and(&gone);
            if let_go {
                view.git.worktree = None;
            }
            if left.is_empty() && closed.is_empty() && !let_go {
                continue;
            }
            for tab in &closed {
                view.unshow(&tab.file);
            }
            view.revision = revision;
            let worktrees = (left.into_values())
                .flat_map(|expanded| expanded.folders.into_keys())
                .chain(closed.into_iter().map(|tab| tab.file.worktree))
                .collect();
            dropped.push((label.clone(), view.clone(), worktrees));
        }
        dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = "/code/app";

    fn file(path: &str) -> TabFile {
        TabFile {
            worktree: PROJECT.into(),
            path: path.into(),
        }
    }

    fn open(view: &mut WindowView, path: &str, place: Place, keep: bool) {
        let target = OpenTarget {
            worktree: PROJECT.into(),
            path: path.into(),
            line: None,
            place,
            keep,
        };
        view.open(PROJECT.into(), target);
    }

    fn tabs(view: &WindowView) -> Vec<(&str, bool)> {
        (view.tabs.iter())
            .map(|tab| (tab.file.path.to_str().unwrap(), tab.preview))
            .collect()
    }

    fn shown(view: &WindowView) -> Vec<Option<&str>> {
        (view.splits.iter())
            .map(|split| split.tab.as_ref().map(|t| t.path.to_str().unwrap()))
            .collect()
    }

    #[test]
    fn a_single_click_replaces_the_preview_tab_until_it_is_kept_and_an_open_file_reuses_its_tab() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", Place::Here, false);
        open(&mut view, "b.rs", Place::Here, false);
        assert_eq!(tabs(&view), [("b.rs", true)]);
        assert_eq!(shown(&view), [Some("b.rs")]);

        view.keep(&file("b.rs"));
        open(&mut view, "c.rs", Place::Here, false);
        open(&mut view, "d.rs", Place::Here, true);
        assert_eq!(
            tabs(&view),
            [("b.rs", false), ("c.rs", true), ("d.rs", false)]
        );

        open(&mut view, "c.rs", Place::Here, true);
        assert_eq!(
            tabs(&view),
            [("b.rs", false), ("c.rs", false), ("d.rs", false)]
        );
        assert_eq!(shown(&view), [Some("c.rs")]);
    }

    #[test]
    fn beside_adds_splits_up_to_three_then_uses_the_next_and_closing_a_tab_closes_its_split() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", Place::Here, true);
        open(&mut view, "b.rs", Place::Beside, true);
        open(&mut view, "c.rs", Place::Beside, true);
        assert_eq!(shown(&view), [Some("a.rs"), Some("b.rs"), Some("c.rs")]);
        assert_eq!(view.focused, 2);

        open(&mut view, "d.rs", Place::Beside, true);
        assert_eq!(shown(&view), [Some("d.rs"), Some("b.rs"), Some("c.rs")]);
        assert_eq!(view.focused, 0);

        open(&mut view, "b.rs", Place::Here, true);
        assert_eq!(view.focused, 1);
        assert_eq!(view.tabs.len(), 4);

        view.close_tab(&file("b.rs"));
        assert_eq!(shown(&view), [Some("d.rs"), Some("c.rs")]);
        view.close_tab(&file("c.rs"));
        view.close_tab(&file("d.rs"));
        assert_eq!(shown(&view), [None]);
        assert_eq!(tabs(&view), [("a.rs", false)]);
    }

    #[test]
    fn markdown_mode_goes_back_to_rendered_when_another_file_shows() {
        let mut view = WindowView::default();
        open(&mut view, "README.md", Place::Here, true);
        view.set_mode(0, SplitMode::Source);
        open(&mut view, "README.md", Place::Here, true);
        assert_eq!(view.splits[0].mode, SplitMode::Source);

        open(&mut view, "docs/x.md", Place::Here, true);
        assert_eq!(view.splits[0].mode, SplitMode::Rendered);
    }

    #[test]
    fn removing_a_project_drops_its_tabs_and_expanded_folders_and_empties_its_splits() {
        let mut views = WindowViews::default();
        views.change("main", |view| {
            open(view, "a.rs", Place::Here, true);
            view.open(
                "/code/api".into(),
                OpenTarget {
                    worktree: "/code/api".into(),
                    path: "lib.rs".into(),
                    line: None,
                    place: Place::Beside,
                    keep: true,
                },
            );
            (view.projects.entry(PROJECT.into()).or_default().folders)
                .insert(PROJECT.into(), [PathBuf::from("src")].into());
        });

        let dropped = views.forget(|project| project == Path::new(PROJECT), |_| false);

        let view = views.view("main");
        assert_eq!(tabs(&view), [("lib.rs", false)]);
        assert_eq!(shown(&view), [None, Some("lib.rs")]);
        assert!(view.projects.is_empty());
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].2, [PathBuf::from(PROJECT)].into());
    }

    #[test]
    fn a_view_saved_before_the_git_panel_existed_still_loads_with_its_tabs() {
        let mut views = WindowViews::default();
        views.change("main", |view| open(view, "a.rs", Place::Here, true));
        let mut saved = serde_json::to_value(&views).unwrap();
        saved["views"]["main"]
            .as_object_mut()
            .unwrap()
            .remove("git");

        let loaded: WindowViews = serde_json::from_value(saved).unwrap();
        let view = loaded.view("main");
        assert_eq!(tabs(&view), [("a.rs", false)]);
        assert_eq!(view.git, GitPanel::default());
    }

    #[test]
    fn a_git_panel_lets_go_of_a_worktree_that_left_the_registry() {
        let linked = PathBuf::from("/code/app-feat");
        let mut views = WindowViews::default();
        for label in ["main", "other"] {
            views.change(label, |view| {
                view.git = GitPanel {
                    open: true,
                    worktree: Some(if label == "main" {
                        linked.clone()
                    } else {
                        PROJECT.into()
                    }),
                }
            });
        }
        let gone = |worktree: &Path| worktree == linked;
        assert!(views.holds_any(|_| false, gone));

        let dropped = views.forget(|_| false, gone);

        assert_eq!(
            views.view("main").git,
            GitPanel {
                open: true,
                worktree: None
            }
        );
        assert_eq!(
            views.view("other").git.worktree,
            Some(PathBuf::from(PROJECT))
        );
        let labels: Vec<_> = dropped.iter().map(|(label, ..)| label.as_str()).collect();
        assert_eq!(labels, ["main"]);
    }
}
