import type { Against, DiffKind_Serialize, FileDiff_Serialize } from "./bindings";
import { defineResource } from "./resource";
import { touches } from "./worktree-files";

export type FileDiff = FileDiff_Serialize;
export type DiffKind = DiffKind_Serialize;
export type { Against, Hunk, ModeChange } from "./bindings";

/**
 * One file of a Worktree, relative to it with `/`, and which Diff of it; `from` is the old
 * path of a staged rename (the Change's `from`), else `null`.
 */
export type FileDiffArgs = {
  worktree: string;
  path: string;
  from: string | null;
  against: Against;
};

/** One file's Diff; read again when its file (or old path) changes, or git state moves. */
export const fileDiff = defineResource({
  read: (commands, { worktree, path, from, against }: FileDiffArgs) =>
    commands.fileDiffGet(worktree, path, from, against),
  event: "worktreeChanged",
  stale: (change, { worktree, path, from }) =>
    change.worktree === worktree &&
    (change.rescan ||
      change.git ||
      change.files.some(touches(path)) ||
      (from !== null && change.files.some(touches(from)))),
});
