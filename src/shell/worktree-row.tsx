import type { Worktree } from "../core";
import { Icon } from "./icons";

export function WorktreeRow({ worktree }: { worktree: Worktree }) {
  const { head } = worktree;
  return (
    <div className="pm-w">
      <span className="brn">
        <Icon name="branch" />
        <span>{head.kind === "branch" ? head.name : `detached at ${head.sha.slice(0, 7)}`}</span>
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
