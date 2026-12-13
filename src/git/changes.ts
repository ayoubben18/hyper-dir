import type { Change, GitStatus, GitStatuses, Letter, Operation, Project, Worktree } from "../core";

/** Statuses by Worktree path. */
export function byWorktree(statuses: GitStatuses | null): Map<string, GitStatus> {
  return new Map(statuses?.worktrees.map((status) => [status.worktree, status]));
}

/**
 * One Change per path, for the Changes overview and the tree. A path deleted in the index but
 * back on disk is two Changes (staged `D`, untracked `?`); the later one, the file on disk, wins.
 */
export function changedFiles(status: GitStatus): Change[] {
  return [...new Map(status.status.changes.map((change) => [change.path, change])).values()];
}

/** Changed files, exact past the listing cap ("N changed" counts files, not Changes). */
export function changedCount(status: GitStatus | undefined): number {
  if (!status) return 0;
  const { changes, total } = status.status;
  return changedFiles(status).length + Math.max(total - changes.length, 0);
}

/** The latest check of any Worktree, in Unix seconds. */
export function lastChecked(statuses: GitStatus[]): number | null {
  const times = statuses.flatMap((status) => (status.checked === null ? [] : [status.checked]));
  return times.length > 0 ? Math.max(...times) : null;
}

/** Changes past the listing cap, for "and N more". */
export function unlisted(status: GitStatus): number {
  return Math.max(status.status.total - status.status.changes.length, 0);
}

/** Changed files across the present Projects' Worktrees. */
export function changedInProjects(projects: Project[], statuses: Map<string, GitStatus>): number {
  return projects
    .filter((project) => !project.missing)
    .flatMap((project) => project.worktrees)
    .reduce((sum, worktree) => sum + changedCount(statuses.get(worktree.path)), 0);
}

/** What the Files tree marks in one Worktree: each changed file's letter, and the folders above them. */
export type TreeMarks = { letters: Map<string, Letter>; folders: Set<string> };

export function treeMarks(status: GitStatus): TreeMarks {
  const letters = new Map<string, Letter>();
  const folders = new Set<string>();
  for (const change of changedFiles(status)) {
    letters.set(change.path, change.letter);
    const parts = change.path.split("/");
    for (let i = 1; i < parts.length; i++) folders.add(parts.slice(0, i).join("/"));
  }
  return { letters, folders };
}

const LETTER_WORDS: Record<Letter, string> = {
  M: "Modified",
  A: "Added",
  D: "Deleted",
  R: "Renamed",
  "?": "Untracked",
  U: "Conflict",
};

export function letterWord(letter: Letter): string {
  return LETTER_WORDS[letter];
}

/** A class name for a letter: `?` is not one. */
export function letterClass(letter: Letter): string {
  return letter === "?" ? "Q" : letter;
}

export function operationLabel(operation: Operation): string {
  switch (operation.kind) {
    case "merging":
      return "Merging";
    case "rebasing":
      return operation.total ? `Rebasing ${operation.step}/${operation.total}` : "Rebasing";
    case "cherryPicking":
      return "Cherry-picking";
    case "reverting":
      return "Reverting";
  }
}

/** The file's name and the folder above it, or `old → new` for a rename. */
export function changeName(change: Change): { name: string; folder: string } {
  if (change.from) return { name: `${change.from} → ${change.path}`, folder: "" };
  const slash = change.path.lastIndexOf("/");
  return { name: change.path.slice(slash + 1), folder: change.path.slice(0, Math.max(slash, 0)) };
}

/** The Worktrees of `project` other than `worktree`. */
export function otherWorktrees(project: Project, worktree: string): Worktree[] {
  return project.worktrees.filter((w) => w.path !== worktree);
}
