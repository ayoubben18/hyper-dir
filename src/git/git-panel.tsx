import { Fragment, useState } from "react";
import {
  type Against,
  type Change,
  type Commit,
  type CommitDetails,
  commitShown,
  type GitStatus,
  gitStatus,
  type Project,
  type TabFile,
  useCommand,
  useResource,
  type Worktree,
} from "../core";
import { FileIcon } from "../file-icons";
import { sameFile } from "../reader/labels";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { plural } from "../shell/plural";
import { useShown } from "../shell/shown";
import { BranchName } from "../shell/worktree-row";
import { ChangeRow } from "./change-row";
import { byWorktree, changeName, letterClass, unlisted } from "./changes";
import {
  AheadBehind,
  ChangedPill,
  CheckedLine,
  LineCounts,
  StatusLetter,
  useNow,
  WorktreeBadges,
} from "./marks";
import { relativeTime } from "./relative-time";

const EMPTY = "Open a file or pick a worktree in Files to see its git status.";

type GitStatusPanelProps = {
  /** The Worktree it shows, if any. */
  worktree: string | null;
  /** What the focused Split shows, to mark its row. */
  shown: TabFile | null;
};

/** One Worktree's git status: branch, Upstream, Changes, recent commits and its shown siblings. */
export function GitStatusPanel({ worktree, shown }: GitStatusPanelProps) {
  const shownState = useShown();
  const statuses = useResource(gitStatus);
  const failed = [shownState, statuses].find((state) => state.status === "error");
  if (failed?.status === "error") {
    return <p className="hint">Git status is unavailable: {failed.error.message}</p>;
  }
  if (shownState.status !== "ready" || statuses.status !== "ready") return null;
  const project = shownState.data.projects.find(
    (p) => !p.missing && p.worktrees.some((w) => w.path === worktree),
  );
  const found = project?.worktrees.find((w) => w.path === worktree);
  if (!project || !found) return <p className="hint">{EMPTY}</p>;
  const byPath = byWorktree(statuses.data);
  const status = byPath.get(found.path);
  return (
    <div className="side-scroll gitp-body">
      <Header project={project} worktree={found} status={status} />
      {status ? (
        <>
          <UpstreamLine status={status} />
          <CheckedLine checked={status.checked} />
          <ChangeSections worktree={found.path} status={status} shown={shown} />
          <Commits worktree={found.path} status={status} />
        </>
      ) : (
        <p className="hint">Checking git status…</p>
      )}
      <OtherWorktrees project={project} worktree={found.path} statuses={byPath} />
    </div>
  );
}

function Header({
  project,
  worktree,
  status,
}: {
  project: Project;
  worktree: Worktree;
  status: GitStatus | undefined;
}) {
  const reveal = useCommand((c) => c.fileReveal);
  const terminal = useCommand((c) => c.worktreeOpenTerminal);
  const failure = reveal.error ?? terminal.error;
  return (
    <div className="gh">
      <div className="gh-p">
        <ProjectAvatar project={project} small />
        {project.name}
      </div>
      <div className="gh-b">
        <BranchName head={worktree.head} />
        <WorktreeBadges worktree={worktree} status={status} />
      </div>
      <span className="pth" title={worktree.path}>
        {worktree.path}
      </span>
      <div className="gh-a">
        <button
          type="button"
          className="btn ghost sm"
          onClick={() => void navigator.clipboard.writeText(worktree.path)}
        >
          <Icon name="copy" />
          Copy path
        </button>
        <button
          type="button"
          className="btn ghost sm"
          onClick={() => void terminal.run(worktree.path)}
        >
          <Icon name="terminal" />
          Open in terminal
        </button>
        <button
          type="button"
          className="btn ghost sm"
          onClick={() => void reveal.run(worktree.path, "")}
        >
          <Icon name="reveal" />
          Reveal in Finder
        </button>
      </div>
      {failure && <p className="error">{failure.message}</p>}
    </div>
  );
}

function UpstreamLine({ status }: { status: GitStatus }) {
  const { upstream, head } = status.status;
  if (!upstream) {
    return (
      <div className="up">
        <div className="row">
          <span>
            {head.kind === "detached"
              ? "No upstream. HEAD is not on a branch."
              : "No upstream. This branch tracks no remote branch."}
          </span>
        </div>
      </div>
    );
  }
  const { ahead, behind } = upstream;
  return (
    <div className="up">
      <span>
        Tracks <code>{upstream.name}</code>
      </span>
      <div className="row">
        {ahead > 0 && (
          <span>
            <b>↑{ahead}</b> {ahead === 1 ? "commit" : "commits"} to push
          </span>
        )}
        {behind > 0 && (
          <span>
            <b>↓{behind}</b> to pull
          </span>
        )}
        {ahead === 0 && behind === 0 && <span>Up to date</span>}
      </div>
    </div>
  );
}

type Listed = { change: Change; letter: Change["letter"]; lines: Change["lines"] };
type Section = { title: string; side: string; against: Against; listed: Listed[] };

function ChangeSections({
  worktree,
  status,
  shown,
}: {
  worktree: string;
  status: GitStatus;
  shown: TabFile | null;
}) {
  const { changes } = status.status;
  if (status.status.total === 0) {
    return (
      <div className="clean-note">
        <Icon name="check" />
        Nothing to commit. The working tree is clean.
      </div>
    );
  }
  const tracked = changes.filter((c) => c.letter !== "U" && c.letter !== "?");
  const sections: Section[] = [
    {
      title: "Conflicts",
      side: "conflicted",
      against: "all",
      listed: changes
        .filter((c) => c.letter === "U")
        .map((change) => ({ change, letter: "U", lines: null })),
    },
    {
      title: "Staged",
      side: "staged",
      against: "staged",
      listed: tracked.flatMap((change) =>
        change.staged ? [{ change, letter: change.staged.letter, lines: change.staged.lines }] : [],
      ),
    },
    {
      title: "Not staged",
      side: "not staged",
      against: "notStaged",
      listed: tracked.flatMap((change) =>
        change.unstaged
          ? [{ change, letter: change.unstaged.letter, lines: change.unstaged.lines }]
          : [],
      ),
    },
    {
      title: "Untracked",
      side: "untracked",
      against: "all",
      listed: changes
        .filter((c) => c.letter === "?")
        .map((change) => ({ change, letter: "?", lines: change.lines })),
    },
  ];
  const more = unlisted(status);
  return (
    <>
      {sections
        .filter(({ listed }) => listed.length > 0)
        .map(({ title, side, against, listed }) => (
          <div key={title} className="gsec">
            <div className="gsec-h">
              {title}
              <span className="n">{listed.length}</span>
            </div>
            {listed.map(({ change, letter, lines }) => (
              <ChangeRow
                key={change.path}
                worktree={worktree}
                change={change}
                letter={letter}
                lines={lines}
                side={side}
                against={against}
                on={sameFile(shown, { worktree, path: change.path })}
              />
            ))}
          </div>
        ))}
      {more > 0 && <p className="hint">and {more} more</p>}
    </>
  );
}

/** The last commits; one opens in place, in full. */
function Commits({ worktree, status }: { worktree: string; status: GitStatus }) {
  const now = useNow();
  const [open, setOpen] = useState<string | null>(null);
  if (status.commits.length === 0) return null;
  return (
    <div className="gsec">
      <div className="gsec-h">Recent commits</div>
      {status.commits.map((commit) => (
        <Fragment key={commit.sha}>
          <CommitRow
            commit={commit}
            now={now}
            open={open === commit.sha}
            onToggle={() => setOpen(open === commit.sha ? null : commit.sha)}
          />
          {open === commit.sha && <CommitCard worktree={worktree} sha={commit.sha} />}
        </Fragment>
      ))}
    </div>
  );
}

function CommitRow({
  commit,
  now,
  open,
  onToggle,
}: {
  commit: Commit;
  now: number;
  open: boolean;
  onToggle: () => void;
}) {
  return (
    <button
      type="button"
      className={open ? "cm on" : "cm"}
      aria-expanded={open}
      title={commit.subject}
      onClick={onToggle}
    >
      <code>{commit.sha}</code>
      <span className="sub">{commit.subject}</span>
      <small>{commit.time !== null && relativeTime(commit.time, now)}</small>
      {commit.unpushed && <span className="np">Not pushed yet</span>}
    </button>
  );
}

const DATE = new Intl.DateTimeFormat("en", { dateStyle: "medium", timeStyle: "short" });

function CommitCard({ worktree, sha }: { worktree: string; sha: string }) {
  const read = useResource(commitShown, { worktree, sha });
  if (read.status === "loading") return <p className="hint cmd">Reading the commit…</p>;
  if (read.status === "error") {
    return <p className="error cmd">Not read: {read.error.message}</p>;
  }
  const { commit } = read.data;
  if (!commit) return <p className="hint cmd">This commit is no longer in the repository.</p>;
  return <CommitBody commit={commit} />;
}

function CommitBody({ commit }: { commit: CommitDetails }) {
  const [subject, ...body] = commit.message.split("\n");
  const rest = body.join("\n").trim();
  const added = commit.files.reduce((sum, f) => sum + (f.lines?.added ?? 0), 0);
  const removed = commit.files.reduce((sum, f) => sum + (f.lines?.removed ?? 0), 0);
  return (
    <div className="cmd">
      <p className="cmd-s">{subject}</p>
      {rest && <p className="cmd-b">{rest}</p>}
      <p className="cmd-m">
        {commit.author} &lt;{commit.email}&gt;
        {commit.time !== null && ` · ${DATE.format(commit.time * 1000)}`}
      </p>
      <div className="cmd-h">
        <code>{commit.sha}</code>
        <button
          type="button"
          className="btn ghost sm"
          onClick={() => void navigator.clipboard.writeText(commit.sha)}
        >
          <Icon name="copy" />
          Copy
        </button>
      </div>
      <div className="cmd-f">
        {plural(commit.total, "file")} changed
        <LineCounts lines={{ added, removed }} />
      </div>
      {commit.files.map((file) => {
        const { name, folder } = changeName(file);
        return (
          <div key={file.path} className={`tr ${letterClass(file.letter)}`} title={file.path}>
            <StatusLetter letter={file.letter} />
            <FileIcon name={file.path.slice(file.path.lastIndexOf("/") + 1)} />
            <span className="nm">{name}</span>
            {folder && (
              <span className="dir-t">
                <span>{folder}</span>
              </span>
            )}
            <LineCounts lines={file.lines} />
          </div>
        );
      })}
      {commit.total > commit.files.length && (
        <p className="hint">and {commit.total - commit.files.length} more</p>
      )}
    </div>
  );
}

function OtherWorktrees({
  project,
  worktree,
  statuses,
}: {
  project: Project;
  worktree: string;
  statuses: Map<string, GitStatus>;
}) {
  const pick = useCommand((c) => c.windowViewGit);
  const others = project.worktrees.filter((other) => other.path !== worktree);
  if (others.length === 0) return null;
  return (
    <div className="gsec ow">
      <div className="gsec-h">Other worktrees of {project.name}</div>
      {others.map((other) => {
        const status = statuses.get(other.path);
        return (
          <button
            key={other.path}
            type="button"
            className="wt"
            title={other.path}
            onClick={() => void pick.run(null, other.path)}
          >
            <BranchName head={other.head} />
            <span className="gst">
              <ChangedPill statuses={[status]} />
              <AheadBehind status={status} />
            </span>
            <span className="wp">
              <span className="pth">{other.path}</span>
              <WorktreeBadges worktree={other} status={status} />
            </span>
          </button>
        );
      })}
    </div>
  );
}
