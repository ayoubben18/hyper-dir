# hyper-dir

An always-open desktop app for reading many local codebases at once: their files, git worktrees, changes and git status, with search across all of them. It reads; it does not edit code or write to git.

## Language

**Project**:
A codebase the user registered by choosing its folder. It owns one or more **Worktrees**.
_Avoid_: Repo, workspace, folder

**Worktree**:
One checkout of a **Project** on disk, as `git worktree list` reports it; the first is the **Main worktree**.
_Avoid_: Branch, checkout, clone

**Main worktree**:
The **Worktree** at the **Project**'s registered folder; the others are linked worktrees.
_Avoid_: Root, primary

**Missing project**:
A registered **Project** whose folder is gone from disk. It stays in the **Registry**, marked, until removed or the folder returns.
_Avoid_: Broken project, stale project

**Repository**:
A git repository on disk, as the core's Git seam sees it. It becomes a **Project** only once registered; the word stays inside the Git seam.
_Avoid_: Repo

**Registry**:
The app-wide list of registered **Projects** and **Groups**, in the user's order, shared by every **Window**.
_Avoid_: Workspace list, recent projects

**Group**:
A named, ordered set of **Projects** in the **Registry**, shared by every **Window**. Never empty: moving out its last **Project** deletes it; deleting it ungroups its **Projects**.
_Avoid_: Folder, collection, workspace

**Window**:
An app window with its own **Window view**.
_Avoid_: Workspace, session

**Window view**:
What one **Window** shows: which **Projects** and **Worktrees** are visible, its **Tabs**, its **Splits**, its **Git panel**, what its **Spotlight** searches, and its Files panel: where it is (the **Projects**, one **Project**, one **Worktree**), its **Pinned worktrees** and **Recent worktrees**, and which **Groups** are open. Restored on relaunch.
_Avoid_: Layout, state

**Hidden project**:
A **Project** hidden in one **Window view**: out of that window's tree, tabs and search, still in the **Registry**.
_Avoid_: Closed project, removed project

**Pinned worktree**:
A **Worktree** the user pinned in one **Window**'s Files panel, to jump back to it.
_Avoid_: Favourite, bookmark

**Recent worktrees**:
The last 8 **Worktrees** one **Window**'s Files panel went to, newest first.
_Avoid_: History (that is Back and Forward)

**Hidden worktree**:
A **Worktree** hidden in one **Window view** while its **Project** stays shown: out of that window's tree, tabs and search.
_Avoid_: Closed worktree

**Split**:
One of up to three side-by-side reading panes in a **Window**. Each shows one **Tab**'s file or its **Diff**, or nothing.
_Avoid_: Pane, column, editor group

**Tab**:
One file of one **Worktree** kept open in a **Window view**. The same path in two **Worktrees** is two **Tabs**.
_Avoid_: Open file, document, editor

**Preview tab**:
The one **Tab** a single click in the tree opens and the next single click replaces, until the user keeps it or another **Split** shows it.
_Avoid_: Temporary tab, transient tab

**Followed path**:
A gitignored path a **Window** reads, so its changes still reach that **Window**.
_Avoid_: Watched ignore, pinned path

**Changes**:
The uncommitted differences of a **Worktree** (staged, not staged, untracked, conflicted), as git reports them.
_Avoid_: Diff list, modifications

**Changes overview**:
Every **Worktree** with **Changes**, grouped by **Project** in **Registry** order, clean ones listed last.
_Avoid_: Changes list, dashboard

**Diff**:
One file's **Changes** read line by line in a **Split**: everything since the last commit, only the staged part, or only the part not staged.
_Avoid_: Patch, delta, compare

**Diff style**:
How a **Diff** is laid out: unified (removed lines above added ones) or side by side. Chosen in **Settings**; a **Split** may override it until the Setting changes.
_Avoid_: Diff mode, diff layout

**Git panel**:
The panel showing one **Worktree**'s git status: the focused **Split**'s, or the one last picked in the tree, until focus moves to another **Tab**. Its open state and **Worktree** are kept in the **Window view**.
_Avoid_: Git sidebar, status panel

**Spotlight**:
The search box centred over a **Window** that matches file names (ranked by score across **Projects**) and contents across its shown **Projects**, within a **Search scope**. Its query, toggles and scope are kept in the **Window view**; a relaunch never reopens it.
_Avoid_: Search panel, global search, quick open

**Find**:
Matching the query inside the one file a **Split** shows (⌘F), with the **Spotlight**'s toggles and matcher. Opening a content result fills the Find of the **Split** that shows it. Not kept anywhere.
_Avoid_: Search (that is the **Spotlight**), find in page

**Upstream**:
The remote branch a **Worktree**'s branch tracks, as git last fetched it. Ahead and behind count commits against it; hyper-dir never fetches.
_Avoid_: Remote, origin

**Operation in progress**:
A merge, rebase, cherry-pick or revert a **Worktree** is in the middle of.
_Avoid_: Git state, pending operation

**Search scope**:
What a search covers: all visible **Projects**, one **Project**, or one **Worktree**.
_Avoid_: Filter, search target

**Theme**:
A named set of colour and font values the UI reads, either light or dark; built-in or a user file.
_Avoid_: Skin, colour scheme

**Missing Theme**:
A chosen **Theme** whose file is gone. The built-in **Theme** of its kind shows, and the choice is kept until the file returns.
_Avoid_: Deleted theme, broken theme

**Appearance**:
Whether the light or the dark **Theme** is shown, or macOS decides (System). The user chooses which **Theme** fills each side.
_Avoid_: Theme mode, colour mode

**Settings**:
The user's app-wide preferences (**Appearance**, the light and dark **Theme**, density, text size, the **Diff style**, the **Search hotkey**, the terminal app, **Launch at login**), shared by every **Window** and kept across relaunches.
_Avoid_: Preferences, config, prefs, Customize

**Search hotkey**:
The key combination that opens the **Spotlight** in the **Last used Window** from any app; pressed again from it, it hides hyper-dir.
_Avoid_: Global shortcut, quick search

**Launch at login**:
The **Setting** that has macOS start hyper-dir when the user logs in, with no **Window** open until one is asked for.
_Avoid_: Login item, quiet launch, open at login

**Last used Window**:
The **Window** focused last, while it is open, else any open one; with none open, every stored **Window view** reopens with the last focused in front.
_Avoid_: Main window, current window

**Menu bar icon**:
hyper-dir's icon in the macOS menu bar, there while the app runs, with or without a **Window**: Search All Projects, New Window, each open **Window**, Settings, Quit.
_Avoid_: Tray, status item

## Relationships

- The **Registry** holds many **Projects**; a **Project** has one **Main worktree** and zero or more linked **Worktrees**.
- A **Project** is in at most one **Group**, and a **Group**'s **Projects** stay together. Every list follows the **Registry** order, a **Group** standing where its first **Project** is.
- Each **Window** has exactly one **Window view**; hiding a **Project** changes only that view. Closing a **Window** forgets its view, unless it is the last; quitting keeps every view.
- A **Project** or **Worktree** that appears after a **Window** opened shows in it, unless that **Window** was opened for a chosen set of **Projects**, one **Worktree**, a folder in one, or one file; there it starts hidden.
- A **Window view** holds many **Tabs**, at most one **Preview tab**, and one to three **Splits**; a **Tab** shows in at most one **Split**.
- A **Search scope** never includes a **Hidden project** of the searching **Window**.

## Example dialogue

> **Dev:** "If I hide api-server in this **Window**, is it gone from the other one?"
> **Domain expert:** "No. Hiding changes this **Window view** only. Removing it from the **Registry** is what takes it out of every **Window**."

## Flagged ambiguities

- "workspace" was used for both the **Registry** and a **Window view**: resolved, the word is not used.
- A **Split**'s view switch reads `File | Changes +a −d`: on screen, "Changes" names that file's **Diff**. The label stays (it shows the file's own **Changes**); in the language the view is the **Diff**, and **Changes** stays a **Worktree**'s differences.
