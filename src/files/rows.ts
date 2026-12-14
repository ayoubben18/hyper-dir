import type {
  Entry,
  Folder,
  FolderArgs,
  Project,
  ResourceState,
  WindowView,
  Worktree,
} from "../core";
import type { Shown } from "../shell/shown";

/**
 * One line of the flattened tree: shown Projects → Worktrees → folders and files, then the
 * Hidden projects section.
 */
export type Row =
  | { kind: "project"; key: string; project: Project; open: boolean }
  | { kind: "worktree"; key: string; worktree: Worktree; open: boolean }
  | { kind: "hiddenWorktree"; key: string; worktree: Worktree }
  | { kind: "hiddenHeader"; key: string; count: number; open: boolean }
  | { kind: "hiddenProject"; key: string; project: Project }
  | {
      kind: "entry";
      key: string;
      worktree: string;
      /** Relative to the Worktree, with `/`. */
      path: string;
      entry: Entry;
      depth: number;
      open: boolean;
    }
  | { kind: "note"; key: string; depth: number; text: string };

export type Listing = (args: FolderArgs) => ResourceState<Folder> | undefined;

/** Every folder whose entries show: expanded, with each ancestor up to its Worktree's row expanded, under an expanded Project. */
export function shownFolders({ projects, view }: Shown): FolderArgs[] {
  return projects.flatMap((project) =>
    projectOpen(project, view)
      ? project.worktrees.flatMap((worktree) => {
          const expanded = expandedIn(view, project, worktree);
          return [...expanded]
            .filter((folder) => shown(folder, expanded))
            .map((folder) => ({ worktree: worktree.path, folder }));
        })
      : [],
  );
}

/** `hiddenOpen`: the Hidden projects section is expanded. */
export function treeRows(shown: Shown, listing: Listing, hiddenOpen: boolean): Row[] {
  const { projects, view } = shown;
  const rows: Row[] = [];
  const addFolder = (worktree: string, folder: string, depth: number, expanded: Set<string>) => {
    const state = listing({ worktree, folder });
    if (state?.status === "error") {
      const text = `Not listed: ${state.error.message}`;
      rows.push({ kind: "note", key: `n:${worktree}\n${folder}`, depth, text });
    }
    if (state?.status !== "ready") return;
    for (const entry of state.data.entries) {
      const path = folder ? `${folder}/${entry.name}` : entry.name;
      const open = entry.kind === "folder" && expanded.has(path);
      rows.push({
        kind: "entry",
        key: `e:${worktree}\n${path}`,
        worktree,
        path,
        entry,
        depth,
        open,
      });
      if (open) addFolder(worktree, path, depth + 1, expanded);
    }
  };

  if (projects.length === 0) {
    const text = "No projects are shown. Add one, or show a hidden project below.";
    rows.push({ kind: "note", key: "n:none", depth: 0, text });
  }
  for (const project of projects) {
    const open = projectOpen(project, view);
    rows.push({ kind: "project", key: `p:${project.path}`, project, open });
    if (!open) continue;
    for (const worktree of project.worktrees) {
      const expanded = expandedIn(view, project, worktree);
      const worktreeOpen = expanded.has("");
      rows.push({ kind: "worktree", key: `w:${worktree.path}`, worktree, open: worktreeOpen });
      if (worktreeOpen) addFolder(worktree.path, "", 2, expanded);
    }
    for (const worktree of shown.hiddenWorktrees.get(project.path) ?? []) {
      rows.push({ kind: "hiddenWorktree", key: `hw:${worktree.path}`, worktree });
    }
  }
  const hidden = shown.hiddenProjects;
  if (hidden.length === 0) return rows;
  rows.push({ kind: "hiddenHeader", key: "h", count: hidden.length, open: hiddenOpen });
  if (!hiddenOpen) return rows;
  const text = "Left out of the tree, tabs and search. Git still tracks them.";
  rows.push({ kind: "note", key: "n:hidden", depth: 1, text });
  for (const project of hidden) {
    rows.push({ kind: "hiddenProject", key: `hp:${project.path}`, project });
  }
  return rows;
}

function projectOpen(project: Project, view: WindowView): boolean {
  return !project.missing && (view.projects[project.path]?.open ?? false);
}

function expandedIn(view: WindowView, project: Project, worktree: Worktree): Set<string> {
  return new Set(view.projects[project.path]?.folders[worktree.path] ?? []);
}

function shown(folder: string, expanded: Set<string>): boolean {
  if (!expanded.has("")) return false;
  const parts = folder.split("/");
  return parts.every((_, i) => expanded.has(parts.slice(0, i + 1).join("/")));
}

/** What an arrow key does on the tree's row at `from`. */
export type TreeStep = { kind: "move"; index: number } | { kind: "toggle" };

/**
 * ↑ ↓ move to the previous or next row that acts; → expands a closed row, else moves to its
 * first child; ← collapses an open row, else moves to its parent. `null`: nothing to do.
 */
export function treeStep(rows: Row[], from: number, key: string): TreeStep | null {
  const row = rows[from];
  const move = (index: number): TreeStep | null => (index < 0 ? null : { kind: "move", index });
  switch (key) {
    case "ArrowDown":
      return move(rows.findIndex((other, i) => i > from && acts(other)));
    case "ArrowUp":
      return move(lastBefore(rows, from, acts));
    case "ArrowRight":
      if (!expandable(row)) return null;
      if (!row.open) return { kind: "toggle" };
      return rows[from + 1] && depth(rows[from + 1]) > depth(row) ? move(from + 1) : null;
    case "ArrowLeft":
      if (expandable(row) && row.open) return { kind: "toggle" };
      return move(lastBefore(rows, from, (other) => acts(other) && depth(other) < depth(row)));
    default:
      return null;
  }
}

function lastBefore(rows: Row[], from: number, test: (row: Row) => boolean): number {
  for (let i = from - 1; i >= 0; i--) if (test(rows[i])) return i;
  return -1;
}

type Expandable = Extract<Row, { open: boolean }>;

function expandable(row: Row): row is Expandable {
  if (row.kind === "project") return !row.project.missing;
  if (row.kind === "entry") return row.entry.kind === "folder";
  return row.kind === "worktree" || row.kind === "hiddenHeader";
}

/** A row the tree's click acts on; the others only hold buttons of their own. */
function acts(row: Row): boolean {
  return row.kind !== "note" && row.kind !== "hiddenWorktree" && row.kind !== "hiddenProject";
}

function depth(row: Row): number {
  switch (row.kind) {
    case "project":
    case "hiddenHeader":
      return 0;
    case "entry":
    case "note":
      return row.depth;
    default:
      return 1;
  }
}
