import {
  type CSSProperties,
  type KeyboardEvent,
  type RefObject,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { folder, type Project, useCommand, useResources, type Worktree } from "../core";
import { FileIcon } from "../file-icons";
import { letterClass, type TreeMarks, treeMarks } from "../git/changes";
import { AheadBehind, ChangedPill, StatusLetter, WorktreeBadges } from "../git/marks";
import { openFromList } from "../reader/labels";
import { VirtualRows, type VirtualRowsHandle } from "../reader/virtual-rows";
import { Icon } from "../shell/icons";
import { BranchName } from "../shell/worktree-row";
import { FilterField, type LevelProps } from "./level";
import { MenuButton } from "./menu";
import { filterRows, type Row, shownFolders, treeRows, treeStep } from "./rows";

/** A folder a landing asked to show: `""` is the Worktree's own. A new object per request. */
export type Reveal = { worktree: string; folder: string };

type TreeLevelProps = LevelProps & {
  project: Project;
  worktree: Worktree;
  reveal: Reveal | null;
  /** The reveal already shown, kept across levels so coming back does not scroll again. */
  revealed: RefObject<Reveal | null>;
};

/** One Worktree: its header (Switch worktree, Pin, the filter) and its file tree. */
export function TreeLevel(props: TreeLevelProps) {
  const { project, worktree, shown, statuses, filter, goTo } = props;
  const status = statuses.get(worktree.path);
  const pin = useCommand((c) => c.windowViewPin);
  const pinned = shown.view.sidebar.pins.includes(worktree.path);
  const [switching, setSwitching] = useState(false);
  return (
    <>
      <header className="fp-head">
        <div className="fp-line">
          <h2 className="fp-title">
            <BranchName head={worktree.head} />
          </h2>
          <WorktreeBadges worktree={worktree} status={status} />
          <span className="fp-grow" />
          <AheadBehind status={status} />
          <ChangedPill statuses={[status]} />
        </div>
        <span className="pth" title={worktree.path}>
          {worktree.path}
        </span>
        <div className="fp-acts">
          <MenuButton
            label="Switch worktree"
            icon="swap"
            count={project.worktrees.length}
            align="start"
            open={switching}
            onOpen={setSwitching}
          >
            <h3 className="fp-sec">{project.name} worktrees</h3>
            {project.worktrees.map((other) => (
              <button
                key={other.path}
                type="button"
                role="menuitemradio"
                aria-checked={other.path === worktree.path}
                className="fp-item"
                title={other.path}
                onClick={() => goTo({ kind: "worktree", path: other.path })}
              >
                <Icon name="check" />
                <BranchName head={other.head} />
                <span className="fp-grow" />
                <ChangedPill statuses={[statuses.get(other.path)]} />
              </button>
            ))}
          </MenuButton>
          <button
            type="button"
            className="btn ghost sm"
            aria-pressed={pinned}
            title={pinned ? "Unpin this worktree" : "Pin this worktree to the Jump menu"}
            onClick={() => void pin.run(worktree.path, !pinned)}
          >
            <Icon name="pin" />
            {pinned ? "Pinned" : "Pin"}
          </button>
        </div>
        <FilterField filter={filter} placeholder="Filter files" />
      </header>
      {pin.error && <p className="error">Not pinned: {pin.error.message}</p>}
      <Tree {...props} />
    </>
  );
}

function Tree({ project, worktree, shown, statuses, filter, reveal, revealed }: TreeLevelProps) {
  const expanded = useMemo(
    () => new Set(shown.view.expanded[project.path]?.[worktree.path] ?? []),
    [shown.view.expanded, project.path, worktree.path],
  );
  const folders = shownFolders(expanded);
  const listings = useResources(
    folder,
    folders.map((path) => ({ worktree: worktree.path, folder: path })),
  );
  const byFolder = new Map(folders.map((path, i) => [path, listings[i]]));
  const rows = filterRows(
    treeRows(expanded, (path) => byFolder.get(path)),
    filter.text,
  );
  const status = statuses.get(worktree.path);
  const marks = useMemo<TreeMarks | undefined>(() => status && treeMarks(status), [status]);

  const expand = useCommand((c) => c.windowViewExpand);
  const open = useCommand((c) => c.windowViewOpen);
  const [selected, setSelected] = useState<string | null>(null);
  const list = useRef<VirtualRowsHandle>(null);

  useEffect(() => {
    if (!reveal || revealed.current === reveal || reveal.worktree !== worktree.path) return;
    const index = rows.findIndex((row) => row.kind === "entry" && row.path === reveal.folder);
    // A landed folder's row shows once its listing and its parents' have loaded.
    if (index < 0 && reveal.folder !== "") return;
    revealed.current = reveal;
    if (index < 0) return;
    setSelected(rows[index].key);
    list.current?.reveal(index);
  }, [reveal, revealed, rows, worktree.path]);

  // A single click opens the Preview tab; a double-click keeps it.
  const pickFile = (row: Entry, keep: boolean) => {
    setSelected(row.key);
    void open.run(openFromList({ worktree: worktree.path, path: row.path }, keep));
  };

  const onRow = (row: Row) => {
    if (row.kind !== "entry") return;
    if (row.entry.kind === "file") return pickFile(row, false);
    setSelected(row.key);
    void expand.run(worktree.path, row.path, !row.open);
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

  const failed = (
    [
      [expand, "Not expanded"],
      [open, "Not opened"],
    ] as const
  ).find(([command]) => command.error);
  return (
    <>
      {failed?.[0].error && (
        <p className="error">
          {failed[1]}: {failed[0].error.message}
        </p>
      )}
      {rows.length === 0 && filter.text.trim() && (
        <p className="hint">No loaded files match “{filter.text.trim()}”.</p>
      )}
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
            marks={marks}
            selected={rows[index].key === selected}
            onClick={() => onRow(rows[index])}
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

type Entry = Row & { kind: "entry" };

type TreeRowProps = {
  row: Row;
  marks: TreeMarks | undefined;
  selected: boolean;
  onClick: () => void;
  onDoubleClick: () => void;
};

function TreeRow({ row, marks, selected, onClick, onDoubleClick }: TreeRowProps) {
  if (row.kind === "note") {
    return (
      <p className="tr note" style={{ "--d": row.depth } as CSSProperties}>
        {row.text}
      </p>
    );
  }
  const isFolder = row.entry.kind === "folder";
  const letter = isFolder ? undefined : marks?.letters.get(row.path);
  const holdsChanges = isFolder && !row.open && marks?.folders.has(row.path);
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
