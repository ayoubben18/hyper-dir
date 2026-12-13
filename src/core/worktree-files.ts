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
