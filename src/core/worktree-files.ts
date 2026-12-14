import { defineResource } from "./resource";

export type { Entry, EntryKind, Folder } from "./bindings";

/** A folder of a Worktree, relative to it with `/`; `""` is the Worktree itself. */
export type FolderArgs = { worktree: string; folder: string };

export const folder = defineResource({
  read: (commands, { worktree, folder }: FolderArgs) => commands.folderList(worktree, folder),
  event: "worktreeChanged",
  // An entry appears or goes when a path directly inside changes; ignore marks move with
  // any `.gitignore` and with git state (the index decides what is tracked).
  stale: (change, { worktree, folder }) =>
    change.worktree === worktree &&
    (change.rescan ||
      change.git ||
      change.files.some((file) => parentOf(file) === folder || isGitignore(file))),
});

function parentOf(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf("/"), 0));
}

function isGitignore(path: string): boolean {
  return path === ".gitignore" || path.endsWith("/.gitignore");
}

export type { FileContent, FilesExist, ReadFile } from "./bindings";

/** A file of a Worktree, relative to it with `/`. */
export type FileArgs = { worktree: string; path: string };

export const file = defineResource({
  read: (commands, { worktree, path }: FileArgs) => commands.fileRead(worktree, path),
  event: "worktreeChanged",
  stale: (change, { worktree, path }) =>
    change.worktree === worktree && (change.rescan || change.files.some(touches(path))),
});

/** Whether a changed path is `path` or a folder holding it: a deleted folder arrives as its own path, not each file under it. */
export function touches(path: string): (changed: string) => boolean {
  return (changed) => changed === path || path.startsWith(`${changed}/`);
}

/** Paths of one Worktree, relative to it with `/`, asked about together. */
export type FilesExistArgs = { worktree: string; paths: string[] };

/** Whether each path is a file, in order; follows files appearing and going. */
export const filesExist = defineResource({
  read: (commands, { worktree, paths }: FilesExistArgs) => commands.filesExist(worktree, paths),
  event: "worktreeChanged",
  stale: (change, { worktree, paths }) =>
    change.worktree === worktree &&
    (change.rescan || paths.some((path) => change.files.some(touches(path)))),
});
