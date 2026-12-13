import type { Head, Worktree } from "../core";
import { Icon } from "./icons";

export function WorktreeRow({ worktree }: { worktree: Worktree }) {
  const { head } = worktree;
  return (
    <div className="pm-w">
      <span className="brn">
        <Icon name="branch" />
        <span>{headName(head)}</span>
      </span>
      {worktree.locked && (
        <span className="bdg" title="Locked with git worktree lock, so prune leaves it alone">
          <Icon name="lock" />
          Locked
        </span>
      )}
      <span className="pth">{worktree.path}</span>
    </div>
  );
}

export function headName(head: Head): string {
  return head.kind === "branch" ? head.name : `detached at ${head.sha.slice(0, 7)}`;
}
