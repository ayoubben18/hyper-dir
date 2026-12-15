import { useRef } from "react";
import {
  type GitStatus,
  gitStatus,
  type Project,
  topLevel,
  useCommand,
  useResource,
  windows,
} from "../core";
import { byWorktree, changedInProjects } from "../git/changes";
import { ProjectAvatar } from "./avatar";
import { Icon } from "./icons";
import { GIT, MODES, type Mode, type PanelLabel } from "./modes";
import { plural } from "./plural";
import { type Dragging, type Drop, entryKey, type RailEntry, useRailDrag } from "./rail-drag";
import { type Shown, useShown } from "./shown";
import { WINDOW_BUTTON } from "./window-popover";

type RailProps = {
  mode: Mode | null;
  onMode: (mode: Mode) => void;
  /** Whether the Spotlight is open. */
  searchOpen: boolean;
  onSearch: () => void;
  gitOpen: boolean;
  onGit: () => void;
  /** Whether the New window popover is open. */
  popover: boolean;
  onPopover: () => void;
  onProject: (path: string) => void;
  /** A drop made a Group (named "New group"), to rename it. */
  onGroupMade: (id: number) => void;
};

export function Rail({
  mode,
  onMode,
  searchOpen,
  onSearch,
  gitOpen,
  onGit,
  popover,
  onPopover,
  onProject,
  onGroupMade,
}: RailProps) {
  const shown = useShown();
  const projects = shown.status === "ready" ? shown.data.projects : [];
  const statuses = useResource(gitStatus);
  const open = useResource(windows);
  const windowCount = open.status === "ready" ? open.data.windows.length : 0;
  const byPath = byWorktree(statuses.status === "ready" ? statuses.data : null);
  const changed = changedInProjects(projects, byPath);
  const button = (m: Mode) => (
    <RailButton
      key={m}
      {...MODES[m]}
      pressed={mode === m}
      onClick={() => onMode(m)}
      badge={m === "changes" && changed > 0 ? { count: changed, says: "changed" } : undefined}
    />
  );
  return (
    <nav className="rail" aria-label="Projects and panels">
      {button("files")}
      <RailButton label="Search" icon="search" keys="⌘⇧F" pressed={searchOpen} onClick={onSearch} />
      {(["changes", "projects"] as const).map(button)}
      <div className="rail-sep" />
      {shown.status === "ready" && (
        <RailProjects
          shown={shown.data}
          statuses={byPath}
          onProject={onProject}
          onGroupMade={onGroupMade}
        />
      )}
      <div className="rail-grow" />
      <RailButton {...GIT} pressed={gitOpen} onClick={onGit} />
      <RailButton
        label="Window"
        icon="window"
        keys="⌘N"
        pressed={popover}
        onClick={onPopover}
        badge={windowCount > 1 ? { count: windowCount, says: "open", neutral: true } : undefined}
        {...{ [WINDOW_BUTTON]: "" }}
      />
      {button("settings")}
    </nav>
  );
}

type RailProjectsProps = {
  shown: Shown;
  statuses: Map<string, GitStatus>;
  onProject: (path: string) => void;
  onGroupMade: (id: number) => void;
};

/** The shown Projects in Registry order, each Group a folder that opens in place, all draggable. */
function RailProjects({ shown, statuses, onProject, onGroupMade }: RailProjectsProps) {
  const list = useRef<HTMLDivElement>(null);
  const openGroup = useCommand((c) => c.windowViewOpenGroup);
  const create = useCommand((c) => c.registryGroupCreate);
  const moveProject = useCommand((c) => c.registryMoveProject);
  const moveGroup = useCommand((c) => c.registryMoveGroup);
  const openGroups = new Set(shown.view.sidebar.openGroups);
  const items = topLevel(shown.projects, shown.registry.groups);
  const entries: RailEntry[] = items.flatMap((item): RailEntry[] => {
    if (item.kind === "project") return [{ kind: "project", path: item.project.path, group: null }];
    const { id } = item.group;
    const isOpen = openGroups.has(id);
    const folder: RailEntry = { kind: "group", id, open: isOpen };
    if (!isOpen) return [folder];
    return [
      folder,
      ...item.projects.map((p) => ({ kind: "project" as const, path: p.path, group: id })),
    ];
  });

  const onDrop = async (drop: Drop) => {
    if (drop.kind === "moveGroup") return void moveGroup.run(drop.id, drop.before);
    if (drop.kind === "moveProject") return void moveProject.run(drop.project, drop.to);
    const made = await create.run(NEW_GROUP, [drop.with, drop.project]);
    if (made.status === "error") return;
    const id = made.data.projects.find((p) => p.path === drop.with)?.group;
    if (id == null) return;
    void openGroup.run(id, true);
    onGroupMade(id);
  };
  const drag = useRailDrag(list, entries, (drop) => void onDrop(drop));
  const target = drag.dragging?.target ?? null;
  const ring = target?.mark.kind === "ring" ? target.mark.key : null;
  const lifted = drag.dragging ? entryKey(drag.dragging.entry) : null;
  const moveError = create.error ?? moveProject.error ?? moveGroup.error;
  const error = moveError ?? openGroup.error;
  const current = currentProject(shown);

  const project = (p: Project, group: number | null) => {
    const entry: RailEntry = { kind: "project", path: p.path, group };
    const key = entryKey(entry);
    return (
      <ProjectButton
        key={p.path}
        project={p}
        current={current === p.path}
        drag={{ key, ring: ring === key, lifted: lifted === key, onPointerDown: drag.start(entry) }}
        onClick={() => onProject(p.path)}
      />
    );
  };

  return (
    <div ref={list} className="rail-projects" onClickCapture={drag.onClickCapture}>
      {items.map((item) => {
        if (item.kind === "project") return project(item.project, null);
        const { group } = item;
        const isOpen = openGroups.has(group.id);
        const entry: RailEntry = { kind: "group", id: group.id, open: isOpen };
        const key = entryKey(entry);
        return (
          <div key={key} className={isOpen ? "rail-group open" : "rail-group"}>
            <GroupButton
              name={group.name}
              projects={item.projects}
              open={isOpen}
              changed={changedInProjects(item.projects, statuses)}
              drag={{
                key,
                ring: ring === key,
                lifted: lifted === key,
                onPointerDown: drag.start(entry),
              }}
              onClick={() => void openGroup.run(group.id, !isOpen)}
            />
            {isOpen && item.projects.map((p) => project(p, group.id))}
          </div>
        );
      })}
      {error && (
        <p className="rail-error" role="alert" title={error.message}>
          {moveError ? "Not moved" : "Not opened"}
        </p>
      )}
      {drag.dragging && <DragOverlay dragging={drag.dragging} shown={shown} list={list} />}
    </div>
  );
}

const NEW_GROUP = "New group";
// How far a line inside an open Group is drawn in from the rail's edges.
const INSET = 10;

/** The Project the Files panel is in (or in one of whose Worktrees), if any. */
function currentProject({ view, projects }: Shown): string | null {
  const { place } = view.sidebar;
  if (place.kind === "project") return place.path;
  if (place.kind === "worktree") {
    return projects.find((p) => p.worktrees.some((w) => w.path === place.path))?.path ?? null;
  }
  return null;
}

/** The ghost under the pointer and the drop line, drawn over the window while dragging. */
function DragOverlay({
  dragging,
  shown,
  list,
}: {
  dragging: Dragging;
  shown: Shown;
  list: React.RefObject<HTMLDivElement | null>;
}) {
  const { entry, x, y, target } = dragging;
  const frame = list.current?.getBoundingClientRect();
  const ghost = entry.kind === "project" ? shown.projects.find((p) => p.path === entry.path) : null;
  const members = entry.kind === "group" ? shown.projects.filter((p) => p.group === entry.id) : [];
  return (
    <>
      <div className="rail-ghost" style={{ transform: `translate(${x - 14}px, ${y - 14}px)` }}>
        {ghost ? <ProjectAvatar project={ghost} /> : <MiniGrid projects={members} />}
      </div>
      {target?.mark.kind === "line" && frame && (
        <div
          className="rail-line"
          style={{
            top: target.mark.y - 1,
            left: frame.left + (target.mark.inset ? INSET : 0),
            width: frame.width - (target.mark.inset ? 2 * INSET : 0),
          }}
        />
      )}
    </>
  );
}

type DragProps = {
  key: string;
  /** Dropping now would land onto it. */
  ring: boolean;
  /** It is the one being dragged. */
  lifted: boolean;
  onPointerDown: (event: React.PointerEvent) => void;
};

function dragClass(base: string, drag: DragProps): string {
  return [base, drag.ring && "drop-onto", drag.lifted && "lifted"].filter(Boolean).join(" ");
}

function GroupButton({
  name,
  projects,
  open,
  changed,
  drag,
  onClick,
}: {
  name: string;
  projects: Project[];
  open: boolean;
  /** Changed files across its Projects. */
  changed: number;
  drag: DragProps;
  onClick: () => void;
}) {
  const words = [
    `${name}, group of ${plural(projects.length, "project")}`,
    ...(changed > 0 ? [`${changed} changed`] : []),
  ].join(", ");
  return (
    <button
      type="button"
      className={dragClass("rb rg", drag)}
      aria-label={words}
      aria-expanded={open}
      title={words}
      data-drag-key={drag.key}
      onPointerDown={drag.onPointerDown}
      onClick={onClick}
    >
      {open ? (
        <span className="rg-open">
          <Icon name="projects" />
        </span>
      ) : (
        <MiniGrid projects={projects} />
      )}
      <span className="lbl">{name}</span>
      {changed > 0 && <span className="badge">{changed}</span>}
    </button>
  );
}

/** Up to four of a Group's Projects as small avatars, two by two. */
function MiniGrid({ projects }: { projects: Project[] }) {
  return (
    <span className="rg-grid">
      {projects.slice(0, 4).map((p) => (
        <ProjectAvatar key={p.path} project={p} small />
      ))}
    </span>
  );
}

function RailButton({
  label,
  icon,
  keys,
  pressed,
  onClick,
  badge,
  ...data
}: PanelLabel & {
  pressed: boolean;
  onClick: () => void;
  /** A count on the button; `neutral` for one that is not a warning. */
  badge?: { count: number; says: string; neutral?: boolean };
}) {
  return (
    <button
      type="button"
      className="rb"
      aria-pressed={pressed}
      aria-label={badge ? `${label}, ${badge.count} ${badge.says}` : undefined}
      onClick={onClick}
      {...data}
    >
      <Icon name={icon} />
      <span className="lbl">{label}</span>
      {keys && <kbd>{keys}</kbd>}
      {badge && <span className={badge.neutral ? "badge n" : "badge"}>{badge.count}</span>}
    </button>
  );
}

function ProjectButton({
  project,
  current,
  drag,
  onClick,
}: {
  project: Project;
  /** The Files panel is in it. */
  current: boolean;
  drag: DragProps;
  onClick: () => void;
}) {
  const words = [
    project.name,
    plural(project.worktrees.length, "worktree"),
    ...(project.missing ? ["folder missing"] : []),
  ].join(", ");
  return (
    <button
      type="button"
      className={dragClass(project.missing ? "rb off" : "rb", drag)}
      aria-label={words}
      aria-current={current || undefined}
      title={words}
      data-drag-key={drag.key}
      onPointerDown={drag.onPointerDown}
      onClick={onClick}
    >
      <ProjectAvatar project={project} />
      <span className="lbl">{project.name}</span>
    </button>
  );
}
