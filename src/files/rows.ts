import type { Entry, Folder, ResourceState } from "../core";

/** One line of one Worktree's tree: its folders and files, depth first. */
export type Row =
  | {
      kind: "entry";
      key: string;
      /** Relative to the Worktree, with `/`. */
      path: string;
      entry: Entry;
      depth: number;
      open: boolean;
    }
  | { kind: "note"; key: string; depth: number; text: string };

/** A folder's listing, by its path relative to the Worktree (`""` is the Worktree's own). */
export type Listing = (folder: string) => ResourceState<Folder> | undefined;

/** Every folder whose entries show: the Worktree's own, and each expanded one under expanded ancestors. */
export function shownFolders(expanded: Set<string>): string[] {
  return ["", ...[...expanded].filter((folder) => folder !== "" && shown(folder, expanded))];
}

export function treeRows(expanded: Set<string>, listing: Listing): Row[] {
  const rows: Row[] = [];
  const addFolder = (folder: string, depth: number) => {
    const state = listing(folder);
    if (state?.status === "error") {
      const text = `Not listed: ${state.error.message}`;
      rows.push({ kind: "note", key: `n:${folder}`, depth, text });
    }
    if (state?.status !== "ready") return;
    for (const entry of state.data.entries) {
      const path = folder ? `${folder}/${entry.name}` : entry.name;
      const open = entry.kind === "folder" && expanded.has(path);
      rows.push({ kind: "entry", key: `e:${path}`, path, entry, depth, open });
      if (open) addFolder(path, depth + 1);
    }
  };
  addFolder("", 0);
  return rows;
}

/** Whether `text` holds `query`, in any case; a blank query matches everything. */
export function matches(text: string, query: string): boolean {
  return text.toLowerCase().includes(query.trim().toLowerCase());
}

/** The entries whose name matches `query`, each under the rows of its folders. */
export function filterRows(rows: Row[], query: string): Row[] {
  if (!query.trim()) return rows;
  const kept = new Set<string>();
  for (const row of rows) {
    if (row.kind !== "entry" || !matches(row.entry.name, query)) continue;
    const parts = row.path.split("/");
    for (let i = 1; i <= parts.length; i++) kept.add(parts.slice(0, i).join("/"));
  }
  return rows.filter((row) => row.kind === "entry" && kept.has(row.path));
}

function shown(folder: string, expanded: Set<string>): boolean {
  const parts = folder.split("/");
  return parts.every((_, i) => expanded.has(parts.slice(0, i + 1).join("/")));
}

/** What an arrow key does on the tree's row at `from`. */
export type TreeStep = { kind: "move"; index: number } | { kind: "toggle" };

/**
 * ↑ ↓ move to the previous or next entry; → expands a closed folder, else moves to its first
 * child; ← collapses an open folder, else moves to its parent. `null`: nothing to do.
 */
export function treeStep(rows: Row[], from: number, key: string): TreeStep | null {
  const row = rows[from];
  const move = (index: number): TreeStep | null => (index < 0 ? null : { kind: "move", index });
  switch (key) {
    case "ArrowDown":
      return move(rows.findIndex((other, i) => i > from && other.kind === "entry"));
    case "ArrowUp":
      return move(lastBefore(rows, from, (other) => other.kind === "entry"));
    case "ArrowRight":
      if (!isFolder(row)) return null;
      if (!row.open) return { kind: "toggle" };
      return rows[from + 1] && rows[from + 1].depth > row.depth ? move(from + 1) : null;
    case "ArrowLeft":
      if (isFolder(row) && row.open) return { kind: "toggle" };
      return move(
        lastBefore(rows, from, (other) => other.kind === "entry" && other.depth < row.depth),
      );
    default:
      return null;
  }
}

function lastBefore(rows: Row[], from: number, test: (row: Row) => boolean): number {
  for (let i = from - 1; i >= 0; i--) if (test(rows[i])) return i;
  return -1;
}

function isFolder(row: Row): row is Row & { kind: "entry" } {
  return row.kind === "entry" && row.entry.kind === "folder";
}
