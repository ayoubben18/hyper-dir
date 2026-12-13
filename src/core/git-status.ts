import type {
  Change_Serialize,
  GitStatus_Serialize,
  GitStatuses_Serialize,
  Side_Serialize,
} from "./bindings";
import { defineResource } from "./resource";

export type GitStatuses = GitStatuses_Serialize;
export type GitStatus = GitStatus_Serialize;
export type Change = Change_Serialize;
export type Side = Side_Serialize;
export type { Commit, Letter, Lines, Operation, Upstream } from "./bindings";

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
