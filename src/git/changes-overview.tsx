import {
  type GitStatus,
  gitStatus,
  type Project,
  type TabFile,
  useCommand,
  useResource,
  type Worktree,
} from "../core";
import { sameFile } from "../reader/labels";
import { MOST_SPLITS } from "../reader/split";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { plural } from "../shell/plural";
import { useShown } from "../shell/shown";
import { BranchName, headName } from "../shell/worktree-row";
import { ChangeRow } from "./change-row";
import { byWorktree, changedCount, changedFiles, oldestCheck, unlisted } from "./changes";
import { AheadBehind, ChangedPill, CheckedLine } from "./marks";

type Entry = { worktree: Worktree; status: GitStatus };

/**
 * Every shown Worktree with Changes, grouped by Project in Registry order; clean ones at the
 * end.
 */
export function ChangesOverview() {
  const shownState = useShown();
  const statuses = useResource(gitStatus);
  const failed = [shownState, statuses].find((state) => state.status === "error");
  if (failed?.status === "error") {
    return <p className="hint">Changes are unavailable: {failed.error.message}</p>;
  }
  if (shownState.status !== "ready" || statuses.status !== "ready") return null;

  const { projects, view } = shownState.data;
  const byPath = byWorktree(statuses.data);
  const present = projects.filter((project) => !project.missing);
  const entries = (project: Project): Entry[] =>
    project.worktrees.flatMap((worktree) => {
      const status = byPath.get(worktree.path);
      return status ? [{ worktree, status }] : [];
    });
  const groups = present
    .map((project) => ({
      project,
      changed: entries(project).filter(({ status }) => status.status.total > 0),
    }))
    .filter(({ changed }) => changed.length > 0);
  const clean = present.flatMap((project) =>
    entries(project)
      .filter(({ status }) => status.status.total === 0)
      .map(({ worktree }) => `${project.name} › ${headName(worktree.head)}`),
  );
  const listed = present.flatMap((project) => entries(project).map(({ status }) => status));
  const changed = groups.flatMap((group) => group.changed);
  const files = changed.reduce((sum, { status }) => sum + changedCount(status), 0);
  const shown = view.splits[view.focused]?.tab;

  return (
    <div className="side-scroll changes">
      <CheckedLine checked={oldestCheck(listed)} />
      {present.length === 0 ? (
        <p className="hint">Add a project to see its changes.</p>
      ) : (
        <p className="side-sum">
          {plural(files, "changed file")} in {plural(changed.length, "worktree")}.
        </p>
      )}
      {groups.map(({ project, changed }) => (
        <div key={project.path} className="cg">
          <div className="cg-h">
            <ProjectAvatar project={project} small />
            <b>{project.name}</b>
          </div>
          {changed.map((entry) => (
            <ChangedWorktree key={entry.worktree.path} {...entry} shown={shown ?? null} />
          ))}
        </div>
      ))}
      {clean.length > 0 && <p className="hint">Clean: {clean.join(", ")}.</p>}
    </div>
  );
}

function ChangedWorktree({ worktree, status, shown }: Entry & { shown: TabFile | null }) {
  const open = useCommand((c) => c.windowViewOpen);
  const files = changedFiles(status);
  const readable = files.slice(0, MOST_SPLITS);
  const more = unlisted(status);
  const readSideBySide = async () => {
    for (const [i, change] of readable.entries()) {
      const where = i === 0 ? "here" : "beside";
      await open.run({
        worktree: worktree.path,
        path: change.path,
        line: null,
        where,
        keep: true,
        view: "diff",
        against: "all",
      });
    }
  };
  return (
    <div className="cw">
      <div className="cw-h">
        <BranchName head={worktree.head} />
        <AheadBehind status={status} />
        <ChangedPill statuses={[status]} />
      </div>
      <div className="cw-p">
        <span className="pth">{worktree.path}</span>
      </div>
      {files.map((change) => (
        <ChangeRow
          key={change.path}
          worktree={worktree.path}
          change={change}
          letter={change.letter}
          lines={change.lines}
          against="all"
          on={sameFile(shown, { worktree: worktree.path, path: change.path })}
        />
      ))}
      {more > 0 && <p className="hint">and {more} more</p>}
      {readable.length > 1 && (
        <button type="button" className="btn sm" onClick={() => void readSideBySide()}>
          <Icon name="split" />
          Read {readable.length} side by side
        </button>
      )}
      {open.error && <p className="error">Not opened: {open.error.message}</p>}
    </div>
  );
}
