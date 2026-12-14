import type { Hit, Project, Search, SearchEntry, SearchResults, Worktree } from "../core";

export type NameEntry = SearchEntry & { kind: "name" };
export type ContentEntry = SearchEntry & { kind: "content" };
type UnlistedEntry = SearchEntry & { kind: "unlisted" };

/** One Project's results in the Search scope, in display order. */
export type Group = {
  project: Project;
  unlisted: UnlistedEntry[];
  /** By score. */
  names: NameEntry[];
  /** By path; a path's differing copies in Worktree order. */
  contents: ContentEntry[];
  /** Name results plus matching lines. */
  count: number;
};

/**
 * One line of the result list. `pick` numbers the rows a click or Enter opens, in order, for
 * the keyboard selection.
 */
export type Row =
  | { kind: "group"; key: string; group: Group; open: boolean }
  | { kind: "sub"; key: string; text: string }
  | { kind: "unlisted"; key: string; entry: UnlistedEntry }
  | { kind: "name"; key: string; entry: NameEntry; pick: number }
  | { kind: "file"; key: string; entry: ContentEntry; pick: number }
  | { kind: "hit"; key: string; entry: ContentEntry; hit: Hit; pick: number };

/** What the Search scope narrows to: a Project path, and within it a Worktree path. */
export type Scoped = { project: string | null; worktree: string | null };

export function scopedIn(search: Search, projects: Project[]): Scoped {
  const { scope } = search;
  if (scope.kind === "all") return { project: null, worktree: null };
  if (scope.kind === "project") return { project: scope.path, worktree: null };
  const owner = projects.find((p) => p.worktrees.some((w) => w.path === scope.path));
  return { project: owner?.path ?? null, worktree: scope.path };
}

/** The results by shown Project, in rail order; empty groups left out. */
export function groupsOf(results: SearchResults, projects: Project[], scoped: Scoped): Group[] {
  const byProject = new Map<string, SearchEntry[]>();
  for (const entry of results.entries.values()) {
    if (scoped.worktree && !inWorktree(entry, scoped.worktree)) continue;
    const list = byProject.get(entry.project) ?? [];
    list.push(entry);
    byProject.set(entry.project, list);
  }
  return projects
    .filter((project) => !scoped.project || project.path === scoped.project)
    .map((project) => groupOf(project, byProject.get(project.path) ?? []))
    .filter((group) => group.count > 0 || group.unlisted.length > 0);
}

function groupOf(project: Project, entries: SearchEntry[]): Group {
  const unlisted: UnlistedEntry[] = [];
  const names: NameEntry[] = [];
  const contents: ContentEntry[] = [];
  for (const entry of entries) {
    if (entry.kind === "unlisted") unlisted.push(entry);
    else if (entry.kind === "name") names.push(entry);
    else contents.push(entry);
  }
  names.sort((a, b) => b.score - a.score || compare(a.path, b.path));
  // Keys end in the copy's number, so equal paths keep Worktree order.
  contents.sort((a, b) => compare(a.path, b.path) || compare(a.key, b.key));
  const count = names.length + contents.reduce((sum, entry) => sum + entry.hits.length, 0);
  return { project, unlisted, names, contents, count };
}

/** Name results plus matching lines, per Worktree: an entry counts for every copy it stands for. */
export function worktreeCounts(results: SearchResults): Map<string, number> {
  const counts = new Map<string, number>();
  for (const entry of results.entries.values()) {
    if (entry.kind === "unlisted") continue;
    const count = entry.kind === "name" ? 1 : entry.hits.length;
    for (const worktree of entry.worktrees)
      counts.set(worktree, (counts.get(worktree) ?? 0) + count);
  }
  return counts;
}

export function rowsOf(groups: Group[], collapsed: readonly string[]): Row[] {
  const rows: Row[] = [];
  let pick = 0;
  for (const group of groups) {
    const { project } = group;
    const open = !collapsed.includes(project.path);
    rows.push({ kind: "group", key: `g\n${project.path}`, group, open });
    if (!open) continue;
    for (const entry of group.unlisted) rows.push({ kind: "unlisted", key: entry.key, entry });
    if (group.names.length > 0) {
      rows.push({ kind: "sub", key: `s\n${project.path}\nnames`, text: "File names" });
      for (const entry of group.names)
        rows.push({ kind: "name", key: entry.key, entry, pick: pick++ });
    }
    if (group.contents.length > 0) {
      rows.push({ kind: "sub", key: `s\n${project.path}\ncontents`, text: "Contents" });
      for (const entry of group.contents) {
        rows.push({ kind: "file", key: entry.key, entry, pick: pick++ });
        for (const hit of entry.hits) {
          rows.push({ kind: "hit", key: `${entry.key}\n${hit.line}`, entry, hit, pick: pick++ });
        }
      }
    }
  }
  return rows;
}

/**
 * The entry's Worktrees as its chips show them: the focused file's Worktree first, else the
 * Main worktree, then the Project's order. The first is the one a click opens.
 */
export function chipOrder(
  entry: NameEntry | ContentEntry,
  project: Project,
  focused: string | null,
): Worktree[] {
  const copies = project.worktrees.filter((w) => entry.worktrees.includes(w.path));
  const first = copies.find((w) => w.path === focused) ?? copies.find((w) => w.main) ?? copies[0];
  return first ? [first, ...copies.filter((w) => w !== first)] : [];
}

function inWorktree(entry: SearchEntry, worktree: string): boolean {
  return entry.kind === "unlisted"
    ? entry.worktree === worktree
    : entry.worktrees.includes(worktree);
}

function compare(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}
