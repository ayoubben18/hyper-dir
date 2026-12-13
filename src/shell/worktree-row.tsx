import type { Head, Worktree } from "../core";
import { Icon } from "./icons";

export function WorktreeRow({ worktree }: { worktree: Worktree }) {
  return (
    <div className="pm-w">
      <BranchName head={worktree.head} />
      {worktree.locked && <LockedBadge />}
      <span className="pth">{worktree.path}</span>
    </div>
  );
}

export function headName(head: Head): string {
  return head.kind === "branch" ? head.name : `detached at ${head.sha.slice(0, 7)}`;
}

export function BranchName({ head }: { head: Head }) {
  return (
    <span className="brn">
      <Icon name="branch" />
      <span>{headName(head)}</span>
    </span>
  );
}

export function LockedBadge() {
  return (
    <span className="bdg" title="Locked with git worktree lock, so prune leaves it alone">
      <Icon name="lock" />
      Locked
    </span>
  );
}
