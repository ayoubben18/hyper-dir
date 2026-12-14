import { useEffect, useRef, useState } from "react";
import {
  type Group,
  type Hideable,
  type Project,
  type TopLevelEntry,
  type TopLevelItem,
  topLevel,
  useCommand,
} from "../core";
import { AddProject } from "./add-project";
import { ProjectAvatar } from "./avatar";
import { Icon } from "./icons";
import type { AddCard } from "./navigation";
import { plural } from "./plural";
import { useShown, useVisibility } from "./shown";
import { headName, WorktreeRow } from "./worktree-row";

type ProjectsPanelProps = {
  /** The add card, while it is open. */
  adding: AddCard | null;
  onAddProject: () => void;
  onCloseAddCard: () => void;
  /** Called with the Project the add card just added, to scroll to its card. */
  onAdded: (path: string) => void;
  /** The Project whose card is scrolled into view. */
  reveal: string | null;
  /** The Group whose heading opens renaming (one a rail drop just made). */
  renaming: number | null;
};

export function ProjectsPanel({
  adding,
  onAddProject,
  onCloseAddCard,
  onAdded,
  reveal,
  renaming,
}: ProjectsPanelProps) {
  const state = useShown();
  const refresh = useCommand((c) => c.registryRefresh);
  const moveProject = useCommand((c) => c.registryMoveProject);
  const moveGroup = useCommand((c) => c.registryMoveGroup);
  const visibility = useVisibility();
  const [grouping, setGrouping] = useState(false);

  if (state.status === "loading") return null;
  if (state.status === "error") {
    return <p className="hint">Projects are unavailable: {state.error.message}</p>;
  }
  const { projects, groups } = state.data.registry;
  const hidden = state.data.hiddenProjects.length;
  const shownWorktrees = new Map(state.data.projects.map((p) => [p.path, p.worktrees]));
  const items = topLevel(projects, groups);
  const moveError = moveProject.error ?? moveGroup.error;

  const entries = items.map(entryOf);
  const card = (project: Project, steps: Steps) => (
    <ProjectCard
      key={project.path}
      project={project}
      shown={shownWorktrees.get(project.path) ?? null}
      visibility={visibility}
      revealed={reveal === project.path}
      groups={groups}
      onGroup={(id) => {
        if (id === project.group) return;
        // Out of its Group, it stays where the Group is, just after it.
        const after = items[items.findIndex((item) => holds(item, project.path)) + 1];
        void moveProject.run(
          project.path,
          id === null
            ? { kind: "topLevel", before: after ? entryOf(after) : null }
            : { kind: "group", id, before: null },
        );
      }}
      steps={steps}
    />
  );

  return (
    <div className="side-scroll pms">
      <div className="pm-top">
        <div className="row">
          {!adding && (
            <button type="button" className="btn primary" onClick={onAddProject}>
              <Icon name="plus" />
              Add project
            </button>
          )}
          {!grouping && projects.length > 0 && (
            <button type="button" className="btn" onClick={() => setGrouping(true)}>
              <Icon name="group" />
              New group
            </button>
          )}
          <button
            type="button"
            className="btn ghost"
            disabled={refresh.pending}
            onClick={() => void refresh.run()}
          >
            <Icon name="refresh" />
            {refresh.pending ? "Refreshing…" : "Refresh"}
          </button>
        </div>
        <small>
          {plural(projects.length, "project")} registered{hidden > 0 && `, ${hidden} hidden`}.
          Hiding keeps a project registered; removing takes it off this list. Files stay on disk
          either way.
        </small>
        {refresh.error && <p className="error">Not refreshed: {refresh.error.message}</p>}
        {visibility.failure && <p className="error">{visibility.failure}</p>}
        {moveError && <p className="error">Not moved: {moveError.message}</p>}
      </div>
      {adding && (
        <AddProject
          key={adding.request?.at}
          folder={adding.request?.folder}
          onClose={onCloseAddCard}
          onAdded={onAdded}
        />
      )}
      {grouping && <NewGroupCard projects={projects} onClose={() => setGrouping(false)} />}
      {items.map((item, i) => {
        if (item.kind === "project") {
          const { path } = item.project;
          return card(
            item.project,
            steps(entries, i, (before) => moveProject.run(path, { kind: "topLevel", before })),
          );
        }
        const { group } = item;
        const paths = item.projects.map((p) => p.path);
        return (
          <section key={`g:${group.id}`} className="pm-group" aria-label={group.name}>
            <GroupHeading
              group={group}
              count={item.projects.length}
              renaming={renaming === group.id}
              steps={steps(entries, i, (before) => moveGroup.run(group.id, before))}
            />
            {item.projects.map((project, j) =>
              card(
                project,
                steps(paths, j, (before) =>
                  moveProject.run(project.path, { kind: "group", id: group.id, before }),
                ),
              ),
            )}
          </section>
        );
      })}
    </div>
  );
}

/** Move up and Move down among an item's siblings; each missing at that end. */
type Steps = { up?: () => void; down?: () => void };

/** The steps of `siblings[at]`, each moving it before the sibling it should then precede. */
function steps<T>(siblings: T[], at: number, moveBefore: (before: T | null) => unknown): Steps {
  return {
    up: at > 0 ? () => void moveBefore(siblings[at - 1]) : undefined,
    down: at < siblings.length - 1 ? () => void moveBefore(siblings[at + 2] ?? null) : undefined,
  };
}

function entryOf(item: TopLevelItem): TopLevelEntry {
  return item.kind === "group"
    ? { kind: "group", id: item.group.id }
    : { kind: "project", path: item.project.path };
}

function holds(item: TopLevelItem, path: string): boolean {
  return item.kind === "group"
    ? item.projects.some((p) => p.path === path)
    : item.project.path === path;
}

type ProjectCardProps = {
  /** As registered. */
  project: Project;
  /** Its Worktrees this Window shows; null when it hides the Project. */
  shown: Project["worktrees"] | null;
  visibility: { hide: (target: Hideable) => void; show: (target: Hideable) => void };
  /** Scrolled into view, once each time it turns true. */
  revealed: boolean;
  /** Every Group, for its Group picker. */
  groups: Group[];
  /** Moves it into the Group `id`, or out of its Group when null. */
  onGroup: (id: number | null) => void;
  steps: Steps;
};

function ProjectCard({
  project,
  shown,
  visibility,
  revealed,
  groups,
  onGroup,
  steps,
}: ProjectCardProps) {
  const card = useRef<HTMLDivElement>(null);
  const [confirming, setConfirming] = useState(false);
  const remove = useCommand((c) => c.registryRemove);

  useEffect(() => {
    if (revealed) card.current?.scrollIntoView({ block: "nearest" });
  }, [revealed]);

  return (
    <div ref={card} className={project.missing ? "pm off" : "pm"}>
      <div className="pm-h">
        <ProjectAvatar project={project} small />
        <span className="t">
          <b>{project.name}</b>
          <span className="pth">{project.path}</span>
        </span>
        {project.missing && <span className="bdg miss">Folder missing</span>}
        {shown ? (
          <button
            type="button"
            className="btn ghost sm"
            onClick={() => visibility.hide({ kind: "project", path: project.path })}
          >
            <Icon name="eyeoff" />
            Hide
          </button>
        ) : (
          <button
            type="button"
            className="btn sm"
            onClick={() => visibility.show({ kind: "project", path: project.path })}
          >
            <Icon name="eye" />
            Show
          </button>
        )}
      </div>
      {project.worktrees.map((worktree) => {
        const off = !shown?.some((w) => w.path === worktree.path);
        const target: Hideable = { kind: "worktree", path: worktree.path };
        return (
          <WorktreeRow key={worktree.path} worktree={worktree} off={off}>
            {shown && project.worktrees.length > 1 && (
              <button
                type="button"
                className="btn ghost sm"
                aria-label={`${off ? "Show" : "Hide"} worktree ${headName(worktree.head)}`}
                onClick={() => (off ? visibility.show(target) : visibility.hide(target))}
              >
                <Icon name={off ? "eye" : "eyeoff"} />
                {off ? "Show" : "Hide"}
              </button>
            )}
          </WorktreeRow>
        );
      })}
      {confirming ? (
        <div className="confirm" role="alert">
          <p>
            Remove <b>{project.name}</b> from the list? Its files stay in{" "}
            <code className="folder-path">{project.path}</code>.
          </p>
          <div className="row">
            <button
              type="button"
              className="btn sm danger"
              disabled={remove.pending}
              onClick={() => void remove.run(project.path)}
            >
              <Icon name="remove" />
              Remove from list
            </button>
            <button type="button" className="btn sm" onClick={() => setConfirming(false)}>
              Keep
            </button>
          </div>
          {remove.error && <p className="error">Not removed: {remove.error.message}</p>}
        </div>
      ) : (
        <div className="pm-f">
          <label className="pm-pick">
            <Icon name="group" />
            Group
            <select
              className="picker"
              aria-label={`Group for ${project.name}`}
              value={project.group ?? ""}
              onChange={(event) => onGroup(event.target.value ? Number(event.target.value) : null)}
            >
              <option value="">No group</option>
              {groups.map((group) => (
                <option key={group.id} value={group.id}>
                  {group.name}
                </option>
              ))}
            </select>
          </label>
          <StepButtons steps={steps} name={project.name} />
          <button type="button" className="btn ghost sm" onClick={() => setConfirming(true)}>
            <Icon name="remove" />
            Remove from list
          </button>
        </div>
      )}
    </div>
  );
}

/** Move up and Move down, each disabled at its end. */
function StepButtons({ steps, name }: { steps: Steps; name: string }) {
  return (
    <>
      <button
        type="button"
        className="btn ghost sm"
        aria-label={`Move ${name} up`}
        disabled={!steps.up}
        onClick={steps.up}
      >
        <Icon name="up" />
        Move up
      </button>
      <button
        type="button"
        className="btn ghost sm"
        aria-label={`Move ${name} down`}
        disabled={!steps.down}
        onClick={steps.down}
      >
        <Icon name="down" />
        Move down
      </button>
    </>
  );
}

type GroupHeadingProps = {
  group: Group;
  count: number;
  /** Opens with its name field, focused. */
  renaming: boolean;
  steps: Steps;
};

function GroupHeading({ group, count, renaming, steps }: GroupHeadingProps) {
  const [editing, setEditing] = useState(renaming);
  const [confirming, setConfirming] = useState(false);
  const rename = useCommand((c) => c.registryGroupRename);
  const remove = useCommand((c) => c.registryGroupDelete);
  const heading = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (renaming) {
      setEditing(true);
      heading.current?.scrollIntoView({ block: "nearest" });
    }
  }, [renaming]);

  const save = async (name: string) => {
    if (name.trim() === group.name) return setEditing(false);
    const result = await rename.run(group.id, name);
    if (result.status === "ok") setEditing(false);
  };

  return (
    <div ref={heading} className="pm-gh">
      <div className="pm-gh-t">
        <Icon name="group" />
        {editing ? (
          <NameField
            label="Group name"
            initial={group.name}
            onSave={(name) => void save(name)}
            onCancel={() => setEditing(false)}
          />
        ) : (
          <h3>{group.name}</h3>
        )}
        <span className="pm-count">{plural(count, "project")}</span>
      </div>
      {rename.error && <p className="error">Not renamed: {rename.error.message}</p>}
      {confirming ? (
        <div className="confirm" role="alert">
          <p>
            Delete the group <b>{group.name}</b>? Its projects stay, ungrouped.
          </p>
          <div className="row">
            <button
              type="button"
              className="btn sm danger"
              disabled={remove.pending}
              onClick={() => void remove.run(group.id)}
            >
              <Icon name="remove" />
              Delete group
            </button>
            <button type="button" className="btn sm" onClick={() => setConfirming(false)}>
              Keep
            </button>
          </div>
          {remove.error && <p className="error">Not deleted: {remove.error.message}</p>}
        </div>
      ) : (
        <div className="pm-f">
          {!editing && (
            <button type="button" className="btn ghost sm" onClick={() => setEditing(true)}>
              <Icon name="edit" />
              Rename
            </button>
          )}
          <StepButtons steps={steps} name={group.name} />
          <button type="button" className="btn ghost sm" onClick={() => setConfirming(true)}>
            <Icon name="remove" />
            Delete group
          </button>
        </div>
      )}
    </div>
  );
}

/** A text field, focused and selected on mount: Enter saves, Escape cancels. */
function NameField({
  label,
  initial,
  onSave,
  onCancel,
}: {
  label: string;
  initial: string;
  onSave: (name: string) => void;
  onCancel: () => void;
}) {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, []);
  return (
    <input
      ref={field}
      className="picker pm-name"
      aria-label={label}
      defaultValue={initial}
      onKeyDown={(event) => {
        if (event.key === "Enter") onSave(event.currentTarget.value);
        else if (event.key === "Escape") onCancel();
        else return;
        event.preventDefault();
        event.stopPropagation();
      }}
    />
  );
}

/** Makes a Group of the Projects picked, all inline. */
function NewGroupCard({ projects, onClose }: { projects: Project[]; onClose: () => void }) {
  const [name, setName] = useState("");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const create = useCommand((c) => c.registryGroupCreate);
  const ready = name.trim() !== "" && picked.size > 0 && !create.pending;

  const submit = async () => {
    if (!ready) return;
    const chosen = projects.filter((p) => picked.has(p.path)).map((p) => p.path);
    const result = await create.run(name, chosen);
    if (result.status === "ok") onClose();
  };
  const toggle = (path: string) =>
    setPicked((now) => {
      const next = new Set(now);
      if (!next.delete(path)) next.add(path);
      return next;
    });

  return (
    <form
      className="addc"
      aria-label="New group"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <h3>
        <Icon name="group" />
        New group
      </h3>
      <input
        className="picker"
        aria-label="Group name"
        placeholder="Name"
        value={name}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") onClose();
        }}
      />
      <p>Projects in it:</p>
      <div className="addc-found">
        {projects.map((project) => (
          <label key={project.path} className="pm-w">
            <input
              type="checkbox"
              checked={picked.has(project.path)}
              onChange={() => toggle(project.path)}
            />
            <span className="brn">
              <ProjectAvatar project={project} small />
              <span>{project.name}</span>
            </span>
          </label>
        ))}
      </div>
      {create.error && <p className="error">Not made: {create.error.message}</p>}
      <div className="row">
        <button type="submit" className="btn sm primary" disabled={!ready}>
          <Icon name="check" />
          Make group
        </button>
        <button type="button" className="btn sm" onClick={onClose}>
          Cancel
        </button>
      </div>
    </form>
  );
}
