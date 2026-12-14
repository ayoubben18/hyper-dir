import type { Hit, Project, Search, SearchEntry, SearchResults, Span, Worktree } from "../core";

export type NameEntry = SearchEntry & { kind: "name" };
export type ContentEntry = SearchEntry & { kind: "content" };
type UnlistedEntry = SearchEntry & { kind: "unlisted" };

/** Name results the Spotlight lists: the best of them, more when names are all it matches. */
const NAMES_ONLY_SHOWN = 50;
const NAMES_SHOWN = 8;
/** Characters a hit snippet keeps before its first match, so the match stays in view. */
const SNIPPET_LEAD = 24;

/**
 * One line of the result list. `pick` numbers the rows ↑, ↓ and Enter move through, in order:
 * every name and every matching line.
 */
export type Row =
  | { kind: "unlisted"; key: string; entry: UnlistedEntry }
  | { kind: "section"; key: string; text: string }
  | { kind: "name"; key: string; entry: NameEntry; pick: number }
  | { kind: "file"; key: string; entry: ContentEntry }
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

/** The results in the Search scope, as the Spotlight lists them. */
export type Listed = {
  rows: Row[];
  /** Rows with a `pick`, in order. */
  picks: (Row & { pick: number })[];
  /** Name results plus matching lines, before the names are cut to the best. */
  total: number;
};

/**
 * The rows: `unlisted` Worktrees, then the best names ranked by score across every Project
 * (ties in rail order, then by path), then the files whose contents match, in rail order and
 * by path, each followed by its lines.
 */
export function listed(results: SearchResults, projects: Project[], scoped: Scoped): Listed {
  const order = new Map(projects.map((project, at) => [project.path, at]));
  const unlisted: UnlistedEntry[] = [];
  const names: NameEntry[] = [];
  const contents: ContentEntry[] = [];
  for (const entry of results.entries.values()) {
    if (!order.has(entry.project)) continue;
    if (scoped.project && entry.project !== scoped.project) continue;
    if (scoped.worktree && !inWorktree(entry, scoped.worktree)) continue;
    if (entry.kind === "unlisted") unlisted.push(entry);
    else if (entry.kind === "name") names.push(entry);
    else contents.push(entry);
  }
  const rail = (a: SearchEntry, b: SearchEntry) =>
    (order.get(a.project) ?? 0) - (order.get(b.project) ?? 0);
  names.sort((a, b) => b.score - a.score || rail(a, b) || compare(a.path, b.path));
  // Keys end in the copy's number, so equal paths keep Worktree order.
  contents.sort((a, b) => rail(a, b) || compare(a.path, b.path) || compare(a.key, b.key));

  const rows: Row[] = unlisted.map((entry) => ({ kind: "unlisted", key: entry.key, entry }));
  let pick = 0;
  const shown = names.slice(0, contents.length > 0 ? NAMES_SHOWN : NAMES_ONLY_SHOWN);
  const sections = shown.length > 0 && contents.length > 0;
  if (sections) rows.push({ kind: "section", key: "s\nnames", text: "File names" });
  for (const entry of shown) rows.push({ kind: "name", key: entry.key, entry, pick: pick++ });
  if (sections) rows.push({ kind: "section", key: "s\ncontents", text: "Contents" });
  for (const entry of contents) {
    rows.push({ kind: "file", key: entry.key, entry });
    for (const hit of entry.hits) {
      rows.push({ kind: "hit", key: `${entry.key}\n${hit.line}`, entry, hit, pick: pick++ });
    }
  }
  const lines = contents.reduce((sum, entry) => sum + entry.hits.length, 0);
  return {
    rows,
    picks: rows.filter((row): row is Row & { pick: number } => "pick" in row),
    total: names.length + lines,
  };
}

/** Name results plus matching lines, per Project path and per Worktree path (each copy). */
export type Counts = { projects: Map<string, number>; worktrees: Map<string, number> };

export function counts(results: SearchResults): Counts {
  const projects = new Map<string, number>();
  const worktrees = new Map<string, number>();
  const add = (map: Map<string, number>, path: string, count: number) =>
    map.set(path, (map.get(path) ?? 0) + count);
  for (const entry of results.entries.values()) {
    if (entry.kind === "unlisted") continue;
    const count = entry.kind === "name" ? 1 : entry.hits.length;
    add(projects, entry.project, count);
    for (const worktree of entry.worktrees) add(worktrees, worktree, count);
  }
  return { projects, worktrees };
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

/** A name's matched characters (UTF-16 offsets) as spans, each run of neighbours one span. */
export function runsOf(positions: number[]): Span[] {
  const spans: Span[] = [];
  for (const at of positions) {
    const last = spans[spans.length - 1];
    if (last && last.end === at) last.end = at + 1;
    else spans.push({ start: at, end: at + 1 });
  }
  return spans;
}

/**
 * The hit's text cut to start at most `SNIPPET_LEAD` characters before its first match, with
 * `…` where it was cut, so the match shows however narrow the list is.
 */
export function snippetOf(hit: Hit): { text: string; ranges: Span[] } {
  const first = hit.ranges[0]?.start ?? 0;
  if (first <= SNIPPET_LEAD + 1) return { text: hit.text, ranges: hit.ranges };
  let cut = first - SNIPPET_LEAD;
  // Never split a surrogate pair.
  if (/[\uDC00-\uDFFF]/.test(hit.text[cut] ?? "")) cut += 1;
  const shift = cut - 1;
  return {
    text: `…${hit.text.slice(cut)}`,
    ranges: hit.ranges.map(({ start, end }) => ({ start: start - shift, end: end - shift })),
  };
}

function inWorktree(entry: SearchEntry, worktree: string): boolean {
  return entry.kind === "unlisted"
    ? entry.worktree === worktree
    : entry.worktrees.includes(worktree);
}

function compare(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}
