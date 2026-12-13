import { type CSSProperties, useEffect, useRef, useState } from "react";
import {
  type FolderArgs,
  folder,
  type Project,
  registry,
  useCommand,
  useResource,
  useResources,
  type WindowView,
  windowView,
} from "../core";
import { VirtualRows, type VirtualRowsHandle } from "../reader/virtual-rows";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { headName } from "../shell/worktree-row";
import { type Row, shownFolders, treeRows } from "./rows";
import "./files.css";

/** A request to expand one Project and scroll it into view; a new object for every request. */
export type Reveal = { path: string };

export function FilesPanel({ reveal }: { reveal: Reveal | null }) {
  const projects = useResource(registry);
  const view = useResource(windowView);

  const failed = [projects, view].find((state) => state.status === "error");
  if (failed?.status === "error") {
    return <p className="hint">Files are unavailable: {failed.error.message}</p>;
  }
  if (projects.status !== "ready" || view.status !== "ready") return null;
  if (projects.data.projects.length === 0) {
    return <p className="hint">Add a project to read its files.</p>;
  }
  return <Tree projects={projects.data.projects} view={view.data} reveal={reveal} />;
}

function Tree({
  projects,
  view,
  reveal,
}: {
  projects: Project[];
  view: WindowView;
  reveal: Reveal | null;
}) {
  const shown = shownFolders(projects, view);
  const listings = useResources(folder, shown);
  const byFolder = new Map(shown.map((args, i) => [folderKey(args), listings[i]]));
  const rows = treeRows(projects, view, (args) => byFolder.get(folderKey(args)));

  const expandProject = useCommand((c) => c.windowViewExpandProject);
  const expand = useCommand((c) => c.windowViewExpand);
  const open = useCommand((c) => c.windowViewOpen);
  const [selected, setSelected] = useState<string | null>(null);
  const list = useRef<VirtualRowsHandle>(null);
  const revealed = useRef<Reveal | null>(null);

  useEffect(() => {
    if (!reveal || revealed.current === reveal) return;
    revealed.current = reveal;
    const index = rows.findIndex(
      (row) => row.kind === "project" && row.project.path === reveal.path,
    );
    const row = rows[index];
    if (row?.kind !== "project") return;
    if (!row.open && !row.project.missing) void expandProject.run(row.project.path, true);
    list.current?.reveal(index);
  }, [reveal, rows, expandProject]);

  // A single click opens the Preview tab; a double-click keeps it.
  const pickFile = (row: Row & { kind: "entry" }, keep: boolean) => {
    setSelected(row.key);
    void open.run({ worktree: row.worktree, path: row.path, line: null, where: "here", keep });
  };

  const onRow = (row: Row) => {
    switch (row.kind) {
      case "project":
        return void expandProject.run(row.project.path, !row.open);
      case "worktree":
        return void expand.run(row.worktree.path, "", !row.open);
      case "entry":
        if (row.entry.kind === "file") return pickFile(row, false);
        setSelected(row.key);
        return void expand.run(row.worktree, row.path, !row.open);
    }
  };

  const failure = expandProject.error ?? expand.error ?? open.error;
  return (
    <>
      {failure && (
        <p className="error">
          {failure === open.error ? "Not opened" : "Not expanded"}: {failure.message}
        </p>
      )}
      <VirtualRows
        ref={list}
        className="side-scroll ftree"
        count={rows.length}
        estimate={26}
        rowKey={(index) => rows[index].key}
        row={(index) => (
          <TreeRow
            row={rows[index]}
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

type TreeRowProps = {
  row: Row;
  selected: boolean;
  onClick: () => void;
  onDoubleClick: () => void;
};

function TreeRow({ row, selected, onClick, onDoubleClick }: TreeRowProps) {
  switch (row.kind) {
    case "project": {
      const { project } = row;
      return (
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
          {project.missing && <span className="bdg miss">Folder missing</span>}
        </button>
      );
    }
    case "worktree":
      return (
        <button
          type="button"
          className="wt"
          aria-expanded={row.open}
          title={row.worktree.path}
          onClick={onClick}
        >
          <Icon name="chev" />
          <span className="brn">
            <Icon name="branch" />
            <span>{headName(row.worktree.head)}</span>
          </span>
          <span className="pth">{row.worktree.path}</span>
        </button>
      );
    case "entry": {
      const isFolder = row.entry.kind === "folder";
      const classes = ["tr", isFolder && "dir", row.entry.ignored && "ign", selected && "on"];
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
          <Icon name={isFolder ? "chev" : "files"} />
          <span className="nm">{row.entry.name}</span>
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

function folderKey({ worktree, folder }: FolderArgs): string {
  return `${worktree}\n${folder}`;
}
