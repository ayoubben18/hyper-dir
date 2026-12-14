import {
  type CSSProperties,
  type KeyboardEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  type FolderArgs,
  folder,
  type GitStatus,
  gitStatus,
  type Hideable,
  useCommand,
  useResource,
  useResources,
} from "../core";
import { FileIcon } from "../file-icons";
import { byWorktree, letterClass, type TreeMarks, treeMarks } from "../git/changes";
import { AheadBehind, ChangedPill, StatusLetter } from "../git/marks";
import { openFromList } from "../reader/labels";
import { VirtualRows, type VirtualRowsHandle } from "../reader/virtual-rows";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { type Shown, useShown, useVisibility } from "../shell/shown";
import { BranchName, headName } from "../shell/worktree-row";
import { type Row, shownFolders, treeRows, treeStep } from "./rows";
import "./files.css";

/**
 * A request to scroll a row into view, a new object for every request: a Project (expanded
 * too), or a folder the core landed on (`""` is the Worktree's row), once its row is listed.
 */
export type Reveal =
  | { kind: "project"; path: string }
  | { kind: "folder"; worktree: string; folder: string };

export function FilesPanel({ reveal }: { reveal: Reveal | null }) {
  const shown = useShown();
  if (shown.status === "error") {
    return <p className="hint">Files are unavailable: {shown.error.message}</p>;
  }
  if (shown.status !== "ready") return null;
  if (shown.data.registry.projects.length === 0) {
    return <p className="hint">Add a project to read its files.</p>;
  }
  return <Tree shown={shown.data} reveal={reveal} />;
}

function Tree({ shown, reveal }: { shown: Shown; reveal: Reveal | null }) {
  const [hiddenOpen, setHiddenOpen] = useState(false);
  const folders = shownFolders(shown);
  const listings = useResources(folder, folders);
  const byFolder = new Map(folders.map((args, i) => [folderKey(args), listings[i]]));
  const rows = treeRows(shown, (args) => byFolder.get(folderKey(args)), hiddenOpen);
  const statusState = useResource(gitStatus);
  const statuses = useMemo(
    () => byWorktree(statusState.status === "ready" ? statusState.data : null),
    [statusState],
  );
  const marks = useMemo(
    () => new Map([...statuses].map(([worktree, status]) => [worktree, treeMarks(status)])),
    [statuses],
  );

  const expandProject = useCommand((c) => c.windowViewExpandProject);
  const expand = useCommand((c) => c.windowViewExpand);
  const open = useCommand((c) => c.windowViewOpen);
  const pickWorktree = useCommand((c) => c.windowViewGit);
  const visibility = useVisibility();
  const [selected, setSelected] = useState<string | null>(null);
  const list = useRef<VirtualRowsHandle>(null);
  const revealed = useRef<Reveal | null>(null);

  useEffect(() => {
    if (!reveal || revealed.current === reveal) return;
    const index = rows.findIndex((row) => isRevealed(row, reveal));
    // A landed folder's row shows once its listing and its parents' have loaded.
    if (index < 0 && reveal.kind === "folder") return;
    revealed.current = reveal;
    const row = rows[index];
    if (!row) return;
    if (row.kind === "project" && !row.open && !row.project.missing) {
      void expandProject.run(row.project.path, true);
    }
    if (row.kind === "entry") setSelected(row.key);
    list.current?.reveal(index);
  }, [reveal, rows, expandProject]);

  // A single click opens the Preview tab; a double-click keeps it.
  const pickFile = (row: Row & { kind: "entry" }, keep: boolean) => {
    setSelected(row.key);
    void open.run(openFromList({ worktree: row.worktree, path: row.path }, keep));
  };

  const onArrow = (event: KeyboardEvent, from: number) => {
    if (!event.key.startsWith("Arrow")) return;
    event.preventDefault();
    const step = treeStep(rows, from, event.key);
    if (step?.kind === "toggle") onRow(rows[from]);
    if (step?.kind !== "move") return;
    setSelected(rows[step.index].key);
    list.current?.focus(step.index);
  };

  const onRow = (row: Row) => {
    switch (row.kind) {
      case "project":
        return void expandProject.run(row.project.path, !row.open);
      case "worktree":
        void pickWorktree.run(null, row.worktree.path);
        return void expand.run(row.worktree.path, "", !row.open);
      case "entry":
        if (row.entry.kind === "file") return pickFile(row, false);
        setSelected(row.key);
        return void expand.run(row.worktree, row.path, !row.open);
      case "hiddenHeader":
        return setHiddenOpen(!row.open);
    }
  };

  const failed = (
    [
      [expandProject, "Not expanded"],
      [expand, "Not expanded"],
      [open, "Not opened"],
    ] as const
  ).find(([command]) => command.error);
  const failure = failed?.[0].error
    ? `${failed[1]}: ${failed[0].error.message}`
    : visibility.failure;
  return (
    <>
      {failure && <p className="error">{failure}</p>}
      <VirtualRows
        ref={list}
        className="side-scroll ftree"
        count={rows.length}
        estimate={26}
        rowKey={(index) => rows[index].key}
        onRowKeyDown={onArrow}
        row={(index) => (
          <TreeRow
            row={rows[index]}
            statuses={statuses}
            marks={marks}
            selected={rows[index].key === selected}
            onClick={() => onRow(rows[index])}
            onHide={visibility.hide}
            onShow={visibility.show}
            onDoubleClick={() => {
              const row = rows[index];
              if (row.kind === "entry" && row.entry.kind === "file") pickFile(row, true);
            }}
          />
        )}
      />
    </>
  );
}

type TreeRowProps = {
  row: Row;
  /** By Worktree path. */
  statuses: Map<string, GitStatus>;
  marks: Map<string, TreeMarks>;
  selected: boolean;
  onClick: () => void;
  onHide: (target: Hideable) => void;
  onShow: (target: Hideable) => void;
  onDoubleClick: () => void;
};

function TreeRow(props: TreeRowProps) {
  const { row, statuses, marks, selected, onClick, onHide, onShow, onDoubleClick } = props;
  switch (row.kind) {
    case "project": {
      const { project } = row;
      return (
        <div className="root-h">
          <button
            type="button"
            className={project.missing ? "root-t off" : "root-t"}
            aria-expanded={project.missing ? undefined : row.open}
            disabled={project.missing}
            title={project.path}
            onClick={onClick}
          >
            <Icon name="chev" />
            <ProjectAvatar project={project} small />
            <span className="rn">{project.name}</span>
            {project.missing ? (
              <span className="bdg miss">Folder missing</span>
            ) : (
              <ChangedPill statuses={project.worktrees.map((w) => statuses.get(w.path))} />
            )}
          </button>
          <button
            type="button"
            className="btn ghost sm"
            aria-label={`Hide ${project.name}`}
            title={`Leave ${project.name} out of this window's tree and tabs`}
            onClick={() => onHide({ kind: "project", path: project.path })}
          >
            <Icon name="eyeoff" />
            Hide
          </button>
        </div>
      );
    }
    case "hiddenWorktree":
      return (
        <div className="hid-wt" title={row.worktree.path}>
          <Icon name="eyeoff" />
          <span>{headName(row.worktree.head)} is hidden</span>
          <button
            type="button"
            className="btn ghost sm"
            onClick={() => onShow({ kind: "worktree", path: row.worktree.path })}
          >
            Show
          </button>
        </div>
      );
    case "hiddenHeader":
      return (
        <button type="button" className="hid-h" aria-expanded={row.open} onClick={onClick}>
          <Icon name="chev" />
          Hidden projects ({row.count})
        </button>
      );
    case "hiddenProject": {
      const { project } = row;
      return (
        <div className="hid-r">
          <ProjectAvatar project={project} small />
          <span className="t">
            <b>{project.name}</b>
            <span className="pth">{project.path}</span>
          </span>
          <button
            type="button"
            className="btn sm"
            onClick={() => onShow({ kind: "project", path: project.path })}
          >
            <Icon name="eye" />
            Show
          </button>
        </div>
      );
    }
    case "worktree": {
      const status = statuses.get(row.worktree.path);
      return (
        <button
          type="button"
          className="wt"
          aria-expanded={row.open}
          title={row.worktree.path}
          onClick={onClick}
        >
          <Icon name="chev" />
          <BranchName head={row.worktree.head} />
          <span className="gst">
            <ChangedPill statuses={[status]} />
            <AheadBehind status={status} />
          </span>
          <span className="pth">{row.worktree.path}</span>
        </button>
      );
    }
    case "entry": {
      const isFolder = row.entry.kind === "folder";
      const worktreeMarks = marks.get(row.worktree);
      const letter = isFolder ? undefined : worktreeMarks?.letters.get(row.path);
      const holdsChanges = isFolder && !row.open && worktreeMarks?.folders.has(row.path);
      const classes = [
        "tr",
        isFolder && "dir",
        row.entry.ignored && "ign",
        letter && letterClass(letter),
        selected && "on",
      ];
      return (
        <button
          type="button"
          className={classes.filter(Boolean).join(" ")}
          style={{ "--d": row.depth } as CSSProperties}
          aria-expanded={isFolder ? row.open : undefined}
          title={row.entry.ignored ? `${row.path} (ignored by git)` : row.path}
          onClick={onClick}
          onDoubleClick={onDoubleClick}
        >
          {isFolder && <Icon name="chev" />}
          <FileIcon name={row.entry.name} kind={row.entry.kind} open={row.open} />
          <span className="nm">{row.entry.name}</span>
          {letter && <StatusLetter letter={letter} />}
          {holdsChanges && <span className="dd" title="Has changes" />}
        </button>
      );
    }
    case "note":
      return (
        <p className="tr note" style={{ "--d": row.depth } as CSSProperties}>
          {row.text}
        </p>
      );
  }
}

function isRevealed(row: Row, reveal: Reveal): boolean {
  if (reveal.kind === "project") return row.kind === "project" && row.project.path === reveal.path;
  if (reveal.folder === "") return row.kind === "worktree" && row.worktree.path === reveal.worktree;
  return row.kind === "entry" && row.worktree === reveal.worktree && row.path === reveal.folder;
}

function folderKey({ worktree, folder }: FolderArgs): string {
  return `${worktree}\n${folder}`;
}
