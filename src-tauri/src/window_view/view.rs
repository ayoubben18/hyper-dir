use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use tauri_specta::Event;

use super::sidebar::{Place, Sidebar};
use super::visibility::{ShownProject, Visibility};
use crate::git::Against;
use crate::menu::MenuAction;
use crate::registry::Registry;
use crate::revision;
use crate::settings::{DiffStyle, present};
use crate::store::Persisted;

/// What one Window shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowView {
    /// The file's revision at this view's last change; the UI drops any payload older than
    /// the one it holds.
    pub revision: u32,
    /// By Project, then Worktree: the Files tree's expanded folders, relative; `""` is the
    /// Worktree's own row.
    pub expanded: BTreeMap<PathBuf, BTreeMap<PathBuf, BTreeSet<PathBuf>>>,
    /// In titlebar order; one per (Worktree, path), at most one of them the Preview tab.
    pub tabs: Vec<Tab>,
    /// One to three, left to right; each Tab shows in at most one.
    pub splits: Vec<Split>,
    /// Index into `splits`.
    pub focused: u32,
    pub git: GitPanel,
    pub visibility: Visibility,
    /// `visibility` resolved against the Registry; Tabs of Worktrees not listed here stay
    /// kept but are not drawn.
    pub shown: Vec<ShownProject>,
    pub search: Search,
    pub sidebar: Sidebar,
    /// The folder last landed on, for the Files tree to scroll into view. Never read back
    /// from disk, so a relaunch does not land again.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub landing: Option<Landing>,
    /// A folder the core could not open (`reach`'s `addProject`), for the Projects panel's
    /// add card to inspect. Never read back from disk, so a relaunch does not ask again.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub add_request: Option<AddRequest>,
    /// An action the menu bar icon or the Search hotkey asked of this Window
    /// (`window_view::request`). Never read back from disk, so a relaunch does not act again.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub menu_request: Option<MenuRequest>,
}

/// A folder `reach` (or a `folder` Opening) landed on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Landing {
    pub worktree: PathBuf,
    /// Relative; `""` is the Worktree's own row.
    pub folder: PathBuf,
    /// New for every landing, so landing on the same folder again scrolls again.
    pub at: u32,
}

/// A folder the add card is asked to inspect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AddRequest {
    pub folder: PathBuf,
    /// New for every request, so asking for the same folder again inspects it again.
    pub at: u32,
}

/// A menu action asked of a Window from outside it; stored rather than emitted because a
/// Window just opened has no listener yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MenuRequest {
    pub action: MenuAction,
    /// New for every request, so asking the same action again acts again.
    pub at: u32,
}

impl Default for WindowView {
    fn default() -> Self {
        Self {
            revision: 0,
            expanded: BTreeMap::new(),
            tabs: Vec::new(),
            splits: vec![Split::default()],
            focused: 0,
            git: GitPanel::default(),
            visibility: Visibility::default(),
            shown: Vec::new(),
            search: Search::default(),
            sidebar: Sidebar::default(),
            landing: None,
            add_request: None,
            menu_request: None,
        }
    }
}

/// What the Window's Spotlight searches; `search` runs it. Its results are never stored.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Search {
    /// The Spotlight is open: only then does a search run. Never read back from disk, so a
    /// relaunch starts with it closed and no scan.
    #[serde(skip_deserializing)]
    pub open: bool,
    pub query: String,
    pub names_only: bool,
    pub regex: bool,
    pub match_case: bool,
    pub whole_word: bool,
    /// Falls back to `all` once what it names is hidden or leaves the Registry.
    pub scope: SearchScope,
}

/// The Search scope: every shown Project, one Project, or one Worktree of one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(tag = "kind", content = "path", rename_all = "camelCase")]
pub enum SearchScope {
    #[default]
    All,
    Project(PathBuf),
    Worktree(PathBuf),
}

impl SearchScope {
    /// Whether this scope searches `project` (a Worktree scope searches its whole Project).
    pub fn includes(&self, project: &ShownProject) -> bool {
        match self {
            Self::All => true,
            Self::Project(path) => &project.path == path,
            Self::Worktree(path) => project.worktrees.contains(path),
        }
    }
}

/// The fields of `Search` to change; an absent field keeps its value.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchChanges {
    #[specta(optional)]
    pub open: Option<bool>,
    #[specta(optional)]
    pub query: Option<String>,
    #[specta(optional)]
    pub names_only: Option<bool>,
    #[specta(optional)]
    pub regex: Option<bool>,
    #[specta(optional)]
    pub match_case: Option<bool>,
    #[specta(optional)]
    pub whole_word: Option<bool>,
    #[specta(optional)]
    pub scope: Option<SearchScope>,
}

impl Search {
    pub fn apply(&mut self, changes: SearchChanges) {
        let SearchChanges {
            open,
            query,
            names_only,
            regex,
            match_case,
            whole_word,
            scope,
        } = changes;
        self.open = open.unwrap_or(self.open);
        self.names_only = names_only.unwrap_or(self.names_only);
        self.regex = regex.unwrap_or(self.regex);
        self.match_case = match_case.unwrap_or(self.match_case);
        self.whole_word = whole_word.unwrap_or(self.whole_word);
        if let Some(query) = query {
            self.query = query;
        }
        if let Some(scope) = scope {
            self.scope = scope;
        }
    }
}

/// The Git panel of one Window.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct GitPanel {
    pub open: bool,
    /// The Worktree it shows: the last one picked, or the focused Split's once focus moves
    /// to another Tab. When that one is hidden or left the Registry, the focused Split's;
    /// unset when it shows nothing.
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
    /// The Tab's file or its Diff; back to `file` when another file shows here, as are
    /// `against` and `style`.
    pub view: SplitView,
    /// Which Diff the `diff` view reads.
    pub against: Against,
    /// Overrides the Settings' Diff style in this Split; a change to the Setting clears it.
    pub style: Option<DiffStyle>,
}

impl Default for Split {
    fn default() -> Self {
        Self {
            tab: None,
            top: 1,
            line: None,
            mode: SplitMode::Rendered,
            view: SplitView::File,
            against: Against::All,
            style: None,
        }
    }
}

/// What a Split shows of its Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SplitView {
    #[default]
    File,
    /// The file's Diff (labelled "Changes" on screen).
    Diff,
}

/// The fields of a Split's view to change; an absent field keeps its value, so a click
/// rendered before the last change never restores what that change cleared.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct SplitViewChanges {
    #[specta(optional)]
    pub view: Option<SplitView>,
    /// Which Diff the `diff` view reads.
    #[specta(optional)]
    pub against: Option<Against>,
    /// The Diff style override; `null` follows the Settings again.
    #[serde(deserialize_with = "present")]
    #[specta(optional, type = Option<DiffStyle>)]
    pub style: Option<Option<DiffStyle>>,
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
    /// From 1: shown with `LEAD_LINES` of context above it, and marked.
    pub line: Option<u32>,
    pub split: SplitChoice,
    /// Keep the Tab; otherwise a new Tab is the Preview tab, replacing the old one.
    pub keep: bool,
    /// Absent: `file`. The Split showing the Tab switches to it, even one already shown.
    #[serde(default)]
    #[specta(optional)]
    pub view: Option<SplitView>,
    /// The Diff a `diff` view reads; absent: `all`.
    #[serde(default)]
    #[specta(optional)]
    pub against: Option<Against>,
}

/// Which Split `window_view_open` shows a file in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SplitChoice {
    /// The focused Split.
    Here,
    /// A new Split right of the focused one, or the next Split when three are open.
    Beside,
}

/// Most Splits a Window view holds; the UI reads it from the bindings.
pub const MOST_SPLITS: usize = 3;

/// Context lines shown above a line an open asks for, as an editor jumping to a line does.
const LEAD_LINES: u32 = 8;

/// Emitted only to the Window whose view changed, after it is saved.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct WindowViewChanged(pub WindowView);

impl WindowView {
    /// Every (Project, Worktree) with expanded folders or Tabs.
    pub fn worktrees(&self) -> BTreeSet<(PathBuf, PathBuf)> {
        let folders = self.expanded.iter().flat_map(|(project, worktrees)| {
            (worktrees.keys()).map(|worktree| (project.clone(), worktree.clone()))
        });
        let tabs = (self.tabs.iter()).map(|tab| (tab.project.clone(), tab.file.worktree.clone()));
        folders.chain(tabs).collect()
    }

    /// The expanded folders (without the Worktree's own row) and the Tabs' files of
    /// `worktree`: the paths that become Followed paths when git ignores them.
    pub fn read_paths(&self, project: &Path, worktree: &Path) -> Vec<PathBuf> {
        let folders = (self.expanded.get(project))
            .and_then(|worktrees| worktrees.get(worktree))
            .into_iter()
            .flatten()
            .filter(|folder| !folder.as_os_str().is_empty());
        let files = (self.tabs.iter())
            .filter(|tab| tab.file.worktree == worktree)
            .map(|tab| &tab.file.path);
        folders.chain(files).cloned().collect()
    }

    /// Every (Project, Worktree) of `worktrees` with its read paths.
    fn read_paths_by_worktree(&self) -> BTreeMap<(PathBuf, PathBuf), BTreeSet<PathBuf>> {
        (self.worktrees().into_iter())
            .map(|(project, worktree)| {
                let paths = self.read_paths(&project, &worktree).into_iter().collect();
                ((project, worktree), paths)
            })
            .collect()
    }

    /// Shows `target` (confined to `project`): in the Split already showing its Tab, which
    /// takes focus, else in the Split `target.where` picks, then switches that Split to
    /// `target.view`. A new Tab that is not kept replaces the Preview tab, unless another
    /// Split shows that one: it is kept there instead. An open `here` is a landing: the
    /// Files panel goes to the file's Worktree.
    pub fn open(&mut self, project: PathBuf, target: OpenTarget) {
        if target.split == SplitChoice::Here {
            self.go(Place::Worktree {
                path: target.worktree.clone(),
            });
        }
        let file = TabFile {
            worktree: target.worktree,
            path: target.path,
        };
        let split = self.split_for(&file, target.split);
        match self.tabs.iter_mut().position(|tab| tab.file == file) {
            Some(found) => self.tabs[found].preview &= !target.keep,
            None => {
                let tab = Tab {
                    project,
                    file: file.clone(),
                    preview: !target.keep,
                };
                match self.tabs.iter().position(|tab| tab.preview) {
                    Some(preview) if !target.keep => match self.showing(&self.tabs[preview].file) {
                        Some(elsewhere) if elsewhere != split => {
                            self.tabs[preview].preview = false;
                            self.tabs.push(tab);
                        }
                        _ => {
                            let replaced = std::mem::replace(&mut self.tabs[preview], tab);
                            self.unshow(&replaced.file);
                        }
                    },
                    _ => self.tabs.push(tab),
                }
            }
        }
        self.focused = split as u32;
        let shown = &mut self.splits[split];
        if shown.tab.as_ref() != Some(&file) {
            *shown = Split {
                tab: Some(file),
                ..Split::default()
            };
        }
        if let Some(line) = target.line {
            shown.top = line.saturating_sub(LEAD_LINES).max(1);
            shown.line = Some(line);
        }
        shown.view = target.view.unwrap_or_default();
        if shown.view == SplitView::Diff {
            shown.against = target.against.unwrap_or_default();
        }
    }

    /// The Split `open` shows `file` in: the one already showing it, else the one `split`
    /// picks, adding it when `beside` has room.
    fn split_for(&mut self, file: &TabFile, choice: SplitChoice) -> usize {
        let focused = self.focused as usize;
        match self.showing(file) {
            Some(split) => split,
            None if choice == SplitChoice::Beside && self.splits.len() < MOST_SPLITS => {
                self.splits.insert(focused + 1, Split::default());
                focused + 1
            }
            None if choice == SplitChoice::Beside => (focused + 1) % self.splits.len(),
            None => focused,
        }
    }

    /// Goes to `place` (see `Sidebar::go`), or to the Projects when this view does not
    /// show it.
    pub fn go(&mut self, place: Place) {
        if place.shown_in(&self.shown) {
            self.sidebar.go(place);
        } else {
            self.sidebar.place = Place::Projects;
        }
    }

    /// Expands `folder` (confined to `worktree` of `project`) with its ancestors up to the
    /// Worktree's row, and lands on it.
    pub fn land_on(&mut self, project: PathBuf, worktree: PathBuf, folder: PathBuf) {
        // `ancestors` ends with `""`, the Worktree's own row.
        (self
            .expanded
            .entry(project)
            .or_default()
            .entry(worktree.clone())
            .or_default())
        .extend(folder.ancestors().map(PathBuf::from));
        self.landing = Some(Landing {
            worktree,
            folder,
            at: revision::next(),
        });
    }

    /// Asks the add card to inspect `folder`.
    pub fn request_add(&mut self, folder: PathBuf) {
        self.add_request = Some(AddRequest {
            folder,
            at: revision::next(),
        });
    }

    /// Asks the Window to act on `action`.
    pub fn request(&mut self, action: MenuAction) {
        self.menu_request = Some(MenuRequest {
            action,
            at: revision::next(),
        });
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

    /// Closes each Tab as `close_tab` would: Close Others, Close to the Right, Close All.
    pub fn close_tabs(&mut self, files: &[TabFile]) {
        for file in files {
            self.close_tab(file);
        }
    }

    /// Adds an empty Split right of the focused one and focuses it; none past three.
    pub fn split(&mut self) {
        if self.splits.len() < MOST_SPLITS {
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

    /// Switching the Split at `split` from its file to its Diff reads all changes, unless
    /// `changes` names `against` too.
    pub fn set_view(&mut self, split: usize, changes: SplitViewChanges) {
        let Some(split) = self.splits.get_mut(split) else {
            return;
        };
        if let Some(view) = changes.view {
            if view == SplitView::Diff && split.view != SplitView::Diff {
                split.against = Against::All;
            }
            split.view = view;
        }
        if let Some(against) = changes.against {
            split.against = against;
        }
        if let Some(style) = changes.style {
            split.style = style;
        }
    }

    /// Recomputes `shown`, closes the Splits showing Tabs it leaves out (empties the only
    /// one), moves the Git panel off a Worktree it leaves out and brings the sidebar in line
    /// (`Sidebar::forget_gone`). Call after every change and every Registry change.
    pub fn resolve(&mut self, registry: &Registry) {
        self.visibility.forget_gone(registry);
        self.shown = self.visibility.shown(registry);
        self.sidebar.forget_gone(registry, &self.shown);
        let shown: BTreeSet<PathBuf> = (self.shown.iter())
            .flat_map(|project| project.worktrees.iter().cloned())
            .collect();
        let hidden: Vec<TabFile> = (self.splits.iter())
            .filter_map(|split| split.tab.clone())
            .filter(|file| !shown.contains(&file.worktree))
            .collect();
        for file in &hidden {
            match self.showing(file) {
                Some(split) if self.splits.len() > 1 => self.close_split(split),
                _ => self.unshow(file),
            }
        }
        if !(self.git.worktree.as_ref()).is_some_and(|worktree| shown.contains(worktree)) {
            self.git.worktree = self.focused_tab().map(|file| file.worktree.clone());
        }
        let scope = &self.search.scope;
        if !(*scope == SearchScope::All || self.shown.iter().any(|p| scope.includes(p))) {
            self.search.scope = SearchScope::All;
        }
    }

    /// The native title: `All projects` while no Project is hidden, else the shown
    /// Projects' names, comma separated.
    pub fn title(&self, registry: &Registry) -> String {
        if self.visibility.hides_no_project() {
            return "All projects".into();
        }
        let names: Vec<&str> = (self.shown.iter())
            .filter_map(|shown| registry.find(&shown.path))
            .map(|project| project.name.as_str())
            .collect();
        if names.is_empty() {
            "No projects".into()
        } else {
            names.join(", ")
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
    /// The view of `label`, resolved against `registry`; an empty one, showing everything,
    /// for a label never seen.
    pub fn view(&self, label: &str, registry: &Registry) -> WindowView {
        let mut view = self.views.get(label).cloned().unwrap_or_default();
        view.resolve(registry);
        view
    }

    /// The labels of every stored view: the Windows open, or reopened at launch.
    pub fn labels(&self) -> impl Iterator<Item = &String> {
        self.views.keys()
    }

    /// `w<n>`, with the smallest n neither a stored view nor an `open` Window has.
    pub fn unused_label(&self, open: &[String]) -> String {
        (1..)
            .map(|n| format!("w{n}"))
            .find(|label| !self.views.contains_key(label) && !open.contains(label))
            .unwrap()
    }

    /// Stores `view` for a new Window `label`, inside `Store::update`.
    pub fn insert(&mut self, label: &str, mut view: WindowView, registry: &Registry) {
        view.resolve(registry);
        view.revision = self.revision + 1;
        self.views.insert(label.to_owned(), view);
    }

    /// Drops the view of a Window the user closed, inside `Store::update`.
    pub fn remove(&mut self, label: &str) {
        self.views.remove(label);
    }

    /// Changes the stored view of `label`, inside `Store::update`, which then bumps the
    /// file's revision to the one the view takes here. A label without one (its Window
    /// closed) is left alone, so a late command never brings a closed Window back. Returns
    /// each (Project, Worktree) whose read paths the change added, removed or released:
    /// the Worktrees whose Followed paths must be handed over again.
    pub fn change(
        &mut self,
        label: &str,
        registry: &Registry,
        change: impl FnOnce(&mut WindowView),
    ) -> BTreeSet<(PathBuf, PathBuf)> {
        let revision = self.revision + 1;
        let Some(view) = self.views.get_mut(label) else {
            return BTreeSet::new();
        };
        let focused = view.focused_tab().cloned();
        let before = view.read_paths_by_worktree();
        change(view);
        view.resolve(registry);
        // The Git panel follows focus to another Tab.
        if let Some(now) = view.focused_tab()
            && focused.as_ref() != Some(now)
        {
            view.git.worktree = Some(now.worktree.clone());
        }
        view.revision = revision;
        let after = view.read_paths_by_worktree();
        (before.keys().chain(after.keys()))
            .filter(|worktree| before.get(*worktree) != after.get(*worktree))
            .cloned()
            .collect()
    }

    /// Clears every Split's Diff style override, inside `Store::update`; returns the labels
    /// of the views that had one.
    pub fn clear_styles(&mut self) -> Vec<String> {
        let revision = self.revision + 1;
        let mut changed = Vec::new();
        for (label, view) in &mut self.views {
            let overridden = view.splits.iter_mut().filter(|split| split.style.is_some());
            let mut cleared = false;
            for split in overridden {
                split.style = None;
                cleared = true;
            }
            if cleared {
                view.revision = revision;
                changed.push(label.clone());
            }
        }
        changed
    }

    /// Brings every view in line with `registry`, inside `Store::update`: drops the
    /// Projects that left it (their expanded folders and Tabs) and resolves the rest again.
    /// Returns each view that changed with its label and the Worktrees it no longer holds.
    pub fn follow_registry(
        &mut self,
        registry: &Registry,
    ) -> Vec<(String, WindowView, BTreeSet<PathBuf>)> {
        let revision = self.revision + 1;
        let removed = |project: &Path| registry.find(project).is_none();
        let mut changed = Vec::new();
        for (label, view) in &mut self.views {
            let before = view.clone();
            let (left, kept) = std::mem::take(&mut view.expanded)
                .into_iter()
                .partition::<BTreeMap<_, _>, _>(|(project, _)| removed(project));
            view.expanded = kept;
            let (closed, tabs) = std::mem::take(&mut view.tabs)
                .into_iter()
                .partition::<Vec<_>, _>(|tab| removed(&tab.project));
            view.tabs = tabs;
            for tab in &closed {
                view.unshow(&tab.file);
            }
            view.resolve(registry);
            if *view == before {
                continue;
            }
            view.revision = revision;
            let worktrees = (left.into_values())
                .flat_map(|worktrees| worktrees.into_keys())
                .chain(closed.into_iter().map(|tab| tab.file.worktree))
                .collect();
            changed.push((label.clone(), view.clone(), worktrees));
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = "/code/app";
    const FEAT: &str = "/code/app-feat";

    fn file(path: &str) -> TabFile {
        TabFile {
            worktree: PROJECT.into(),
            path: path.into(),
        }
    }

    fn open(view: &mut WindowView, path: &str, split: SplitChoice, keep: bool) {
        let target = OpenTarget {
            worktree: PROJECT.into(),
            path: path.into(),
            line: None,
            split,
            keep,
            view: None,
            against: None,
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
        open(&mut view, "a.rs", SplitChoice::Here, false);
        open(&mut view, "b.rs", SplitChoice::Here, false);
        assert_eq!(tabs(&view), [("b.rs", true)]);
        assert_eq!(shown(&view), [Some("b.rs")]);

        view.keep(&file("b.rs"));
        open(&mut view, "c.rs", SplitChoice::Here, false);
        open(&mut view, "d.rs", SplitChoice::Here, true);
        assert_eq!(
            tabs(&view),
            [("b.rs", false), ("c.rs", true), ("d.rs", false)]
        );

        open(&mut view, "c.rs", SplitChoice::Here, true);
        assert_eq!(
            tabs(&view),
            [("b.rs", false), ("c.rs", false), ("d.rs", false)]
        );
        assert_eq!(shown(&view), [Some("c.rs")]);
    }

    #[test]
    fn an_open_at_a_line_keeps_lines_above_it_in_view() {
        let mut view = WindowView::default();
        for (line, top) in [(627, 627 - LEAD_LINES), (3, 1)] {
            let target = OpenTarget {
                worktree: PROJECT.into(),
                path: "a.rs".into(),
                line: Some(line),
                split: SplitChoice::Here,
                keep: false,
                view: None,
                against: None,
            };
            view.open(PROJECT.into(), target);
            assert_eq!((view.splits[0].top, view.splits[0].line), (top, Some(line)));
        }
    }

    #[test]
    fn a_single_click_keeps_a_preview_tab_another_split_shows() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", SplitChoice::Here, false);
        view.split();
        open(&mut view, "b.rs", SplitChoice::Here, false);
        assert_eq!(tabs(&view), [("a.rs", false), ("b.rs", true)]);
        assert_eq!(shown(&view), [Some("a.rs"), Some("b.rs")]);

        open(&mut view, "c.rs", SplitChoice::Here, false);
        assert_eq!(tabs(&view), [("a.rs", false), ("c.rs", true)]);
        assert_eq!(shown(&view), [Some("a.rs"), Some("c.rs")]);
    }

    #[test]
    fn beside_adds_splits_up_to_three_then_uses_the_next_and_closing_a_tab_closes_its_split() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", SplitChoice::Here, true);
        open(&mut view, "b.rs", SplitChoice::Beside, true);
        open(&mut view, "c.rs", SplitChoice::Beside, true);
        assert_eq!(shown(&view), [Some("a.rs"), Some("b.rs"), Some("c.rs")]);
        assert_eq!(view.focused, 2);

        open(&mut view, "d.rs", SplitChoice::Beside, true);
        assert_eq!(shown(&view), [Some("d.rs"), Some("b.rs"), Some("c.rs")]);
        assert_eq!(view.focused, 0);

        open(&mut view, "b.rs", SplitChoice::Here, true);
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
    fn closing_several_tabs_keeps_the_rest_and_their_splits() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", SplitChoice::Here, true);
        open(&mut view, "b.rs", SplitChoice::Beside, true);
        open(&mut view, "c.rs", SplitChoice::Here, true);
        assert_eq!(shown(&view), [Some("a.rs"), Some("c.rs")]);

        view.close_tabs(&[file("a.rs"), file("b.rs")]);
        assert_eq!(tabs(&view), [("c.rs", false)]);
        assert_eq!(shown(&view), [Some("c.rs")]);

        view.close_tabs(&[file("c.rs")]);
        assert!(view.tabs.is_empty());
        assert_eq!(shown(&view), [None]);
    }

    #[test]
    fn opening_a_shown_tab_from_a_changes_row_flips_its_split_to_that_diff() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", SplitChoice::Here, true);
        view.set_view(
            0,
            SplitViewChanges {
                style: Some(Some(DiffStyle::SideBySide)),
                ..SplitViewChanges::default()
            },
        );
        view.open(
            PROJECT.into(),
            OpenTarget {
                worktree: PROJECT.into(),
                path: "a.rs".into(),
                line: None,
                split: SplitChoice::Beside,
                keep: true,
                view: Some(SplitView::Diff),
                against: Some(Against::Staged),
            },
        );
        let split = &view.splits[0];
        assert_eq!(view.splits.len(), 1);
        assert_eq!(
            (split.view, split.against, split.style),
            (
                SplitView::Diff,
                Against::Staged,
                Some(DiffStyle::SideBySide)
            )
        );

        open(&mut view, "a.rs", SplitChoice::Here, true);
        assert_eq!(view.splits[0].view, SplitView::File);
        open(&mut view, "b.rs", SplitChoice::Here, true);
        assert_eq!(
            view.splits[0],
            Split {
                tab: Some(file("b.rs")),
                ..Split::default()
            }
        );
    }

    #[test]
    fn a_change_to_the_diff_style_setting_clears_every_override() {
        let registry = app_with_feat();
        let mut views = WindowViews::default();
        for label in ["main", "other"] {
            views.insert(label, WindowView::default(), &registry);
        }
        views.change("main", &registry, |view| {
            view.set_view(
                0,
                SplitViewChanges {
                    view: Some(SplitView::Diff),
                    style: Some(Some(DiffStyle::SideBySide)),
                    ..SplitViewChanges::default()
                },
            )
        });

        assert_eq!(views.clear_styles(), ["main"]);
        assert_eq!(views.view("main", &registry).splits[0].style, None);
        assert!(views.clear_styles().is_empty());

        // A click rendered before the clear names only what it changes.
        views.change("main", &registry, |view| {
            view.set_view(
                0,
                SplitViewChanges {
                    against: Some(Against::Staged),
                    ..SplitViewChanges::default()
                },
            )
        });
        let split = &views.view("main", &registry).splits[0];
        assert_eq!((split.against, split.style), (Against::Staged, None));
    }

    #[test]
    fn switching_a_split_to_its_diff_reads_all_changes_and_an_absent_field_keeps_its_value() {
        let mut view = WindowView::default();
        open(&mut view, "a.rs", SplitChoice::Here, true);
        let change = |view: &mut WindowView, changes| view.set_view(0, changes);
        change(
            &mut view,
            SplitViewChanges {
                view: Some(SplitView::Diff),
                against: Some(Against::NotStaged),
                style: Some(Some(DiffStyle::Unified)),
            },
        );
        change(
            &mut view,
            SplitViewChanges {
                view: Some(SplitView::File),
                ..SplitViewChanges::default()
            },
        );
        let split = &view.splits[0];
        assert_eq!(
            (split.view, split.against, split.style),
            (
                SplitView::File,
                Against::NotStaged,
                Some(DiffStyle::Unified)
            )
        );

        change(
            &mut view,
            SplitViewChanges {
                view: Some(SplitView::Diff),
                ..SplitViewChanges::default()
            },
        );
        assert_eq!(view.splits[0].against, Against::All);

        change(
            &mut view,
            SplitViewChanges {
                style: Some(None),
                ..SplitViewChanges::default()
            },
        );
        assert_eq!(view.splits[0].style, None);
    }

    #[test]
    fn markdown_mode_goes_back_to_rendered_when_another_file_shows() {
        let mut view = WindowView::default();
        open(&mut view, "README.md", SplitChoice::Here, true);
        view.set_mode(0, SplitMode::Source);
        open(&mut view, "README.md", SplitChoice::Here, true);
        assert_eq!(view.splits[0].mode, SplitMode::Source);

        open(&mut view, "docs/x.md", SplitChoice::Here, true);
        assert_eq!(view.splits[0].mode, SplitMode::Rendered);
    }

    const API: &str = "/code/api";

    fn app() -> Registry {
        Registry::of(&[(PROJECT, &[PROJECT])])
    }

    fn app_and_api() -> Registry {
        Registry::of(&[(PROJECT, &[PROJECT]), (API, &[API])])
    }

    /// `/code/app` with the linked Worktree `/code/app-feat`.
    fn app_with_feat() -> Registry {
        Registry::of(&[(PROJECT, &[PROJECT, FEAT])])
    }

    fn app_with_feat_and_api() -> Registry {
        Registry::of(&[(PROJECT, &[PROJECT, FEAT]), (API, &[API])])
    }

    #[test]
    fn removing_a_project_drops_its_tabs_and_expanded_folders_and_empties_its_splits() {
        let mut views = WindowViews::default();
        views.insert("main", WindowView::default(), &app_and_api());
        views.change("main", &app_and_api(), |view| {
            open(view, "a.rs", SplitChoice::Here, true);
            view.open(
                "/code/api".into(),
                OpenTarget {
                    worktree: "/code/api".into(),
                    path: "lib.rs".into(),
                    line: None,
                    split: SplitChoice::Beside,
                    keep: true,
                    view: None,
                    against: None,
                },
            );
            (view.expanded.entry(PROJECT.into()).or_default())
                .insert(PROJECT.into(), [PathBuf::from("src")].into());
        });
        let without_app = {
            let mut registry = app_and_api();
            registry.remove(Path::new(PROJECT));
            registry
        };

        let dropped = views.follow_registry(&without_app);

        let view = views.view("main", &without_app);
        assert_eq!(tabs(&view), [("lib.rs", false)]);
        assert_eq!(shown(&view), [None, Some("lib.rs")]);
        assert!(view.expanded.is_empty());
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].2, [PathBuf::from(PROJECT)].into());
    }

    #[test]
    fn a_view_saved_before_the_git_panel_and_visibility_existed_loads_showing_everything() {
        let registry = app_with_feat();
        let mut views = WindowViews::default();
        views.insert("main", WindowView::default(), &registry);
        views.change("main", &registry, |view| {
            open(view, "a.rs", SplitChoice::Here, true)
        });
        let mut saved = serde_json::to_value(&views).unwrap();
        let main = saved["views"]["main"].as_object_mut().unwrap();
        for field in ["git", "visibility", "shown", "search"] {
            main.remove(field);
        }
        for field in ["view", "against", "style"] {
            main["splits"][0].as_object_mut().unwrap().remove(field);
        }

        let loaded: WindowViews = serde_json::from_value(saved).unwrap();
        let view = loaded.view("main", &registry);
        assert_eq!(tabs(&view), [("a.rs", false)]);
        assert_eq!(view.splits[0].view, SplitView::File);
        assert_eq!(view.git.worktree, Some(PathBuf::from(PROJECT)));
        assert_eq!(view.visibility, Visibility::default());
        let worktrees = [PathBuf::from(PROJECT), "/code/app-feat".into()];
        assert_eq!(view.shown[0].worktrees, worktrees);
    }

    #[test]
    fn a_view_saved_before_the_sidebar_loads_at_the_projects_and_drops_its_open_rows() {
        let registry = app_with_feat();
        let saved = serde_json::json!({
            "views": { "main": {
                "projects": { PROJECT: { "open": true, "folders": { PROJECT: ["", "src"] } } },
                "tabs": [],
                "splits": [{}],
            } },
            "revision": 3,
        });

        let loaded: WindowViews = serde_json::from_value(saved).unwrap();
        let view = loaded.view("main", &registry);
        assert_eq!(view.sidebar, Sidebar::default());
        assert_eq!(view.sidebar.place, Place::Projects);
        assert!(view.expanded.is_empty());
    }

    #[test]
    fn an_open_here_lands_the_files_panel_on_its_worktree_and_an_open_beside_does_not() {
        let registry = app_with_feat();
        let mut views = WindowViews::default();
        views.insert("main", WindowView::default(), &registry);
        views.change("main", &registry, |view| {
            open_in(view, FEAT, "a.rs", SplitChoice::Beside)
        });
        let view = views.view("main", &registry);
        assert_eq!(view.sidebar.place, Place::Projects);
        assert!(view.sidebar.recents.is_empty());

        views.change("main", &registry, |view| {
            open_in(view, FEAT, "b.rs", SplitChoice::Here)
        });
        let view = views.view("main", &registry);
        assert_eq!(view.sidebar.place, Place::Worktree { path: FEAT.into() });
        assert_eq!(view.sidebar.recents, [PathBuf::from(FEAT)]);

        views.change("main", &registry, |view| hide_feat(view, &registry));
        let view = views.view("main", &registry);
        assert_eq!(view.sidebar.place, Place::Projects);
        assert_eq!(view.sidebar.recents, [PathBuf::from(FEAT)]);

        views.change("main", &registry, |view| {
            view.go(Place::Worktree { path: FEAT.into() })
        });
        assert_eq!(views.view("main", &registry).sidebar.place, Place::Projects);
    }

    #[test]
    fn a_git_panel_lets_go_of_a_worktree_that_left_the_registry() {
        let linked = PathBuf::from("/code/app-feat");
        let mut views = WindowViews::default();
        for label in ["main", "other"] {
            views.insert(label, WindowView::default(), &app_with_feat());
            views.change(label, &app_with_feat(), |view| {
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

        let without_linked = app();
        let dropped = views.follow_registry(&without_linked);

        assert_eq!(
            views.view("main", &without_linked).git,
            GitPanel {
                open: true,
                worktree: None
            }
        );
        assert_eq!(
            views.view("other", &without_linked).git.worktree,
            Some(PathBuf::from(PROJECT))
        );
        // Both views showed the linked Worktree, so both change.
        let labels: Vec<_> = dropped.iter().map(|(label, ..)| label.as_str()).collect();
        assert_eq!(labels, ["main", "other"]);
    }

    fn open_in(view: &mut WindowView, worktree: &str, path: &str, split: SplitChoice) {
        let target = OpenTarget {
            worktree: worktree.into(),
            path: path.into(),
            line: None,
            split,
            keep: true,
            view: None,
            against: None,
        };
        view.open(PROJECT.into(), target);
    }

    fn preview_in(view: &mut WindowView, worktree: &str, path: &str) {
        let target = OpenTarget {
            worktree: worktree.into(),
            path: path.into(),
            line: None,
            split: SplitChoice::Here,
            keep: false,
            view: None,
            against: None,
        };
        view.open(PROJECT.into(), target);
    }

    #[test]
    fn a_change_names_every_worktree_whose_read_paths_it_changed_released_ones_too() {
        let registry = app_with_feat();
        let mut views = WindowViews::default();
        views.insert("main", WindowView::default(), &registry);
        let worktree = |path: &str| (PathBuf::from(PROJECT), PathBuf::from(path));

        let opened = views.change("main", &registry, |view| preview_in(view, PROJECT, "a.log"));
        assert_eq!(opened, [worktree(PROJECT)].into());

        let replaced = views.change("main", &registry, |view| preview_in(view, FEAT, "b.log"));
        assert_eq!(replaced, [worktree(PROJECT), worktree(FEAT)].into());
        let view = views.view("main", &registry);
        assert!(
            view.read_paths(Path::new(PROJECT), Path::new(PROJECT))
                .is_empty()
        );

        let focused = views.change("main", &registry, |view| view.focus(0));
        assert!(focused.is_empty());
    }

    fn hide_feat(view: &mut WindowView, registry: &Registry) {
        let feat = crate::window_view::Hideable::Worktree(FEAT.into());
        view.visibility.hide(&feat, registry);
    }

    fn show_feat(view: &mut WindowView, registry: &Registry) {
        let feat = crate::window_view::Hideable::Worktree(FEAT.into());
        view.visibility.show(&feat, registry);
    }

    #[test]
    fn hiding_a_worktree_keeps_its_tabs_closes_their_splits_and_show_draws_them_again() {
        let registry = app_with_feat();
        let mut views = WindowViews::default();
        for label in ["split", "single"] {
            views.insert(label, WindowView::default(), &registry);
        }
        views.change("split", &registry, |view| {
            open_in(view, PROJECT, "a.rs", SplitChoice::Here);
            open_in(view, FEAT, "b.rs", SplitChoice::Beside);
        });
        views.change("single", &registry, |view| {
            open_in(view, FEAT, "b.rs", SplitChoice::Here)
        });

        for label in ["split", "single"] {
            views.change(label, &registry, |view| hide_feat(view, &registry));
        }

        let split = views.view("split", &registry);
        assert_eq!(tabs(&split), [("a.rs", false), ("b.rs", false)]);
        assert_eq!(shown(&split), [Some("a.rs")]);
        let single = views.view("single", &registry);
        assert_eq!(tabs(&single), [("b.rs", false)]);
        assert_eq!(shown(&single), [None]);
        assert_eq!(single.shown[0].worktrees, [PathBuf::from(PROJECT)]);

        views.change("single", &registry, |view| show_feat(view, &registry));
        let single = views.view("single", &registry);
        assert_eq!(tabs(&single), [("b.rs", false)]);
        assert_eq!(
            single.shown[0].worktrees,
            [PathBuf::from(PROJECT), FEAT.into()]
        );
    }

    #[test]
    fn a_git_panel_lets_go_of_a_hidden_worktree_for_the_focused_tabs() {
        let registry = app_with_feat();
        let mut views = WindowViews::default();
        views.insert("main", WindowView::default(), &registry);
        views.change("main", &registry, |view| {
            open_in(view, PROJECT, "a.rs", SplitChoice::Here)
        });
        views.change("main", &registry, |view| {
            view.git = GitPanel {
                open: true,
                worktree: Some(FEAT.into()),
            }
        });

        views.change("main", &registry, |view| hide_feat(view, &registry));

        let git = views.view("main", &registry).git;
        assert_eq!(git.worktree, Some(PathBuf::from(PROJECT)));
    }

    #[test]
    fn the_title_names_what_the_window_shows() {
        let registry = app_with_feat_and_api();
        let title = |visibility: Visibility| {
            let mut views = WindowViews::default();
            let view = WindowView {
                visibility,
                ..WindowView::default()
            };
            views.insert("main", view, &registry);
            views.view("main", &registry).title(&registry)
        };

        assert_eq!(title(Visibility::default()), "All projects");
        let group = Visibility::only_projects([PathBuf::from("/code/api"), PROJECT.into()]);
        assert_eq!(title(group), "app, api");
        assert_eq!(
            title(Visibility::only_worktree(PROJECT.into(), FEAT.into())),
            "app"
        );
        let mut api_hidden = Visibility::default();
        let api = crate::window_view::Hideable::Project("/code/api".into());
        api_hidden.hide(&api, &registry);
        assert_eq!(title(api_hidden), "app");
    }

    #[test]
    fn a_new_window_takes_the_smallest_label_no_stored_view_or_open_window_has() {
        let registry = app();
        let mut views = WindowViews::default();
        for label in ["main", "w1", "w3"] {
            views.insert(label, WindowView::default(), &registry);
        }
        assert_eq!(views.unused_label(&["w2".into()]), "w4");

        views.remove("w1");
        assert_eq!(views.unused_label(&["w2".into()]), "w1");
        assert_eq!(views.labels().collect::<Vec<_>>(), ["main", "w3"]);
    }

    fn set_search(views: &mut WindowViews, registry: &Registry, changes: SearchChanges) {
        views.change("main", registry, |view| view.search.apply(changes));
    }

    #[test]
    fn a_search_change_keeps_what_it_leaves_out_and_a_scope_falls_back_to_all_once_gone() {
        let registry = app_with_feat_and_api();
        let mut views = WindowViews::default();
        views.insert("main", WindowView::default(), &registry);
        let toggles = SearchChanges {
            query: Some("nee".into()),
            regex: Some(true),
            whole_word: Some(true),
            scope: Some(SearchScope::Worktree(FEAT.into())),
            ..SearchChanges::default()
        };
        set_search(&mut views, &registry, toggles);

        let typed = SearchChanges {
            query: Some("needle".into()),
            ..SearchChanges::default()
        };
        set_search(&mut views, &registry, typed);
        let search = views.view("main", &registry).search;
        assert_eq!(search.query, "needle");
        assert!(search.regex && search.whole_word && !search.match_case);
        assert_eq!(search.scope, SearchScope::Worktree(FEAT.into()));

        views.change("main", &registry, |view| hide_feat(view, &registry));
        assert_eq!(views.view("main", &registry).search.scope, SearchScope::All);

        let api = SearchChanges {
            scope: Some(SearchScope::Project(API.into())),
            ..SearchChanges::default()
        };
        set_search(&mut views, &registry, api);
        let without_api = app_with_feat();
        views.follow_registry(&without_api);
        let search = views.view("main", &without_api).search;
        assert_eq!(search.scope, SearchScope::All);
        assert_eq!(search.query, "needle");
    }

    #[test]
    fn landing_on_a_folder_expands_it_with_every_ancestor_each_time_anew() {
        let mut view = WindowView::default();
        view.land_on(PROJECT.into(), FEAT.into(), "src/ui/menu".into());

        let folders: Vec<&str> = (view.expanded[Path::new(PROJECT)][Path::new(FEAT)].iter())
            .map(|folder| folder.to_str().unwrap())
            .collect();
        assert_eq!(folders, ["", "src", "src/ui", "src/ui/menu"]);
        let first = view.landing.clone().unwrap();
        assert_eq!(first.worktree, PathBuf::from(FEAT));
        assert_eq!(first.folder, PathBuf::from("src/ui/menu"));

        view.land_on(PROJECT.into(), FEAT.into(), "src/ui/menu".into());
        assert_ne!(view.landing.unwrap().at, first.at);
    }

    #[test]
    fn requests_reach_the_ui_but_are_never_read_back_from_the_stored_file() {
        let mut view = WindowView::default();
        view.land_on(PROJECT.into(), PROJECT.into(), "docs".into());
        view.request_add("/code/not-a-repo".into());
        view.request(MenuAction::ToggleSearch { was_active: true });

        let sent = serde_json::to_value(&view).unwrap();
        assert_eq!(sent["landing"]["folder"], "docs");
        assert_eq!(sent["addRequest"]["folder"], "/code/not-a-repo");
        assert_eq!(
            sent["menuRequest"]["action"],
            serde_json::json!({ "toggleSearch": { "wasActive": true } })
        );

        let relaunched: WindowView = serde_json::from_value(sent).unwrap();
        assert_eq!(relaunched.landing, None);
        assert_eq!(relaunched.add_request, None);
        assert_eq!(relaunched.menu_request, None);
        assert!(relaunched.expanded[Path::new(PROJECT)].contains_key(Path::new(PROJECT)));
    }

    #[test]
    fn a_restored_view_has_the_spotlight_closed_and_keeps_its_query() {
        let mut view = WindowView::default();
        view.search.apply(SearchChanges {
            open: Some(true),
            query: Some("needle".into()),
            ..SearchChanges::default()
        });

        let sent = serde_json::to_value(&view).unwrap();
        assert_eq!(sent["search"]["open"], true);

        let relaunched: WindowView = serde_json::from_value(sent).unwrap();
        assert!(!relaunched.search.open);
        assert_eq!(relaunched.search.query, "needle");
    }
}
