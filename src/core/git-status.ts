import type {
  Change_Serialize,
  CommitDetails_Serialize,
  CommitFile_Serialize,
  CommitShown_Serialize,
  GitStatus_Serialize,
  GitStatuses_Serialize,
  Side_Serialize,
} from "./bindings";
import { defineResource } from "./resource";

export type GitStatuses = GitStatuses_Serialize;
export type GitStatus = GitStatus_Serialize;
export type Change = Change_Serialize;
export type Side = Side_Serialize;
export type CommitShown = CommitShown_Serialize;
export type CommitDetails = CommitDetails_Serialize;
export type CommitFile = CommitFile_Serialize;
export type { Commit, Letter, Lines, Operation, Upstream } from "./bindings";

/** A commit of a Worktree, by the sha its `Commit` lists. */
export type CommitArgs = { worktree: string; sha: string };

/** Every Worktree's git status, patched one Worktree at a time; read it through the Registry. */
export const gitStatus = defineResource({
  read: (commands) => commands.gitStatusGet(),
  event: "gitStatusChanged",
  fold: (held, status) => {
    const at = held.worktrees.findIndex((s) => s.worktree === status.worktree);
    if (at >= 0 && held.worktrees[at].revision >= status.revision) return held;
    const worktrees =
      at >= 0 ? held.worktrees.map((s, i) => (i === at ? status : s)) : [...held.worktrees, status];
    return { revision: Math.max(held.revision, status.revision), worktrees };
  },
});

/** One commit in full; read again only if git state moves (a commit's content never changes). */
export const commitShown = defineResource({
  read: (commands, { worktree, sha }: CommitArgs) => commands.gitCommitGet(worktree, sha),
  event: "worktreeChanged",
  stale: (change, { worktree }) => change.worktree === worktree && (change.rescan || change.git),
});
