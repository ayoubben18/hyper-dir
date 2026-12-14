import { useState } from "react";
import { type GitStatus, type Project, topLevel, useCommand } from "../core";
import { AheadBehind, ChangedPill, WorktreeBadges } from "../git/marks";
import { ProjectAvatar } from "../shell/avatar";
import { Icon } from "../shell/icons";
import { plural } from "../shell/plural";
import { useVisibility } from "../shell/shown";
import { BranchName, headName } from "../shell/worktree-row";
import { FilterField, type LevelProps, onListKey } from "./level";
import { matches } from "./rows";

/** The shown Projects in Registry order, under their Groups, then the Hidden projects. */
export function ProjectsLevel({ shown, statuses, filter, goTo }: LevelProps) {
  const openGroup = useCommand((c) => c.windowViewOpenGroup);
  const visibility = useVisibility();
  const [hiddenOpen, setHiddenOpen] = useState(false);
  const query = filter.text;
  const items = topLevel(
    shown.projects.filter((project) => matches(project.name, query)),
    shown.registry.groups,
  );
  const openGroups = new Set(shown.view.sidebar.openGroups);
  const hidden = shown.hiddenProjects.filter((project) => matches(project.name, query));
  const row = (project: Project) => (
    <ProjectRow
      key={project.path}
      project={project}
      statuses={statuses}
      onGo={() => goTo({ kind: "project", path: project.path })}
      onHide={() => visibility.hide({ kind: "project", path: project.path })}
    />
  );
  const failure =
    (openGroup.error && `Not opened: ${openGroup.error.message}`) || visibility.failure;

  return (
    <>
      <header className="fp-head">
        <FilterField filter={filter} placeholder="Filter projects" />
      </header>
      {failure && <p className="error">{failure}</p>}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: keys bubble up from its rows */}
      <div className="side-scroll fp-list" onKeyDown={(event) => onListKey(event, () => {})}>
        {shown.projects.length === 0 && (
          <p className="hint">No projects are shown. Add one, or show a hidden project below.</p>
        )}
        {shown.projects.length > 0 && items.length === 0 && (
          <p className="hint">No projects match “{query.trim()}”.</p>
        )}
        {items.map((item) => {
          if (item.kind === "project") return row(item.project);
          const { group, projects } = item;
          // A filter shows its matches in every Group, folded or not.
          const open = openGroups.has(group.id) || query.trim() !== "";
          return (
            <section key={`g:${group.id}`} className="fp-group" aria-label={group.name}>
              <button
                type="button"
                className="fp-row fp-group-h"
                aria-expanded={open}
                onClick={() => void openGroup.run(group.id, !openGroups.has(group.id))}
              >
                <Icon name="chev" />
                <Icon name="group" />
                <span className="fp-name">{group.name}</span>
                <span className="fp-count" title={plural(projects.length, "project")}>
                  {projects.length}
                </span>
              </button>
              {open && projects.map(row)}
            </section>
          );
        })}
        {hidden.length > 0 && (
          <>
            <button
              type="button"
              className="fp-row hid-h"
              aria-expanded={hiddenOpen}
              onClick={() => setHiddenOpen(!hiddenOpen)}
            >
              <Icon name="chev" />
              Hidden projects ({hidden.length})
            </button>
            {hiddenOpen && (
              <>
                <p className="hint">
                  Left out of the tree, tabs and search. Git still tracks them.
                </p>
                {hidden.map((project) => (
                  <div key={project.path} className="hid-r">
                    <ProjectAvatar project={project} small />
                    <span className="t">
                      <b>{project.name}</b>
                      <span className="pth">{project.path}</span>
                    </span>
                    <button
                      type="button"
                      className="btn sm"
                      onClick={() => visibility.show({ kind: "project", path: project.path })}
                    >
                      <Icon name="eye" />
                      Show
                    </button>
                  </div>
                ))}
              </>
            )}
          </>
        )}
      </div>
    </>
  );
}

type ProjectRowProps = {
  project: Project;
  statuses: Map<string, GitStatus>;
  onGo: () => void;
  onHide: () => void;
};

function ProjectRow({ project, statuses, onGo, onHide }: ProjectRowProps) {
  return (
    <div className="fp-project">
      <button
        type="button"
        className="fp-row"
        disabled={project.missing}
        title={project.path}
        onClick={onGo}
      >
        <ProjectAvatar project={project} />
        <span className="fp-t">
          <span className="fp-name">{project.name}</span>
          <span className="fp-sub">{plural(project.worktrees.length, "worktree")}</span>
        </span>
        {project.missing ? (
          <span className="bdg">Folder missing</span>
        ) : (
          <ChangedPill statuses={project.worktrees.map((w) => statuses.get(w.path))} />
        )}
        <Icon name="chev" />
      </button>
      <button
        type="button"
        className="btn ghost sm"
        aria-label={`Hide ${project.name}`}
        title={`Leave ${project.name} out of this window's tree and tabs`}
        onClick={onHide}
      >
        <Icon name="eyeoff" />
        Hide
      </button>
    </div>
  );
}

/** One Project's shown Worktrees, then its hidden ones with their Show. */
export function WorktreesLevel({
  project,
  shown,
  statuses,
  filter,
  goTo,
}: LevelProps & { project: Project }) {
  const visibility = useVisibility();
  const pins = new Set(shown.view.sidebar.pins);
  const worktrees = project.worktrees.filter((worktree) =>
    matches(headName(worktree.head), filter.text),
  );
  const hidden = shown.hiddenWorktrees.get(project.path) ?? [];
  return (
    <>
      <header className="fp-head">
        <div className="fp-id">
          <ProjectAvatar project={project} />
          <div>
            <h2 className="fp-title">{project.name}</h2>
            <span className="pth">{project.path}</span>
          </div>
        </div>
        <FilterField filter={filter} placeholder="Filter worktrees" />
      </header>
      {visibility.failure && <p className="error">{visibility.failure}</p>}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: keys bubble up from its rows */}
      <div
        className="side-scroll fp-list"
        onKeyDown={(event) => onListKey(event, () => goTo({ kind: "projects" }))}
      >
        {project.missing && (
          <p className="hint">The folder is missing: {project.path} is not on disk.</p>
        )}
        {worktrees.length === 0 && filter.text.trim() && (
          <p className="hint">No worktrees match “{filter.text.trim()}”.</p>
        )}
        {worktrees.map((worktree) => {
          const status = statuses.get(worktree.path);
          return (
            <button
              key={worktree.path}
              type="button"
              className="fp-row fp-worktree"
              title={worktree.path}
              onClick={() => goTo({ kind: "worktree", path: worktree.path })}
            >
              <span className="fp-line">
                <BranchName head={worktree.head} />
                <WorktreeBadges worktree={worktree} status={status} />
                {pins.has(worktree.path) && (
                  <span className="fp-pin" title="Pinned">
                    <Icon name="pin" />
                  </span>
                )}
                <span className="fp-grow" />
                <AheadBehind status={status} />
                <ChangedPill statuses={[status]} />
              </span>
              <span className="pth">{worktree.path}</span>
            </button>
          );
        })}
        {hidden.map((worktree) => (
          <div key={worktree.path} className="hid-wt" title={worktree.path}>
            <Icon name="eyeoff" />
            <span>{headName(worktree.head)} is hidden</span>
            <button
              type="button"
              className="btn ghost sm"
              onClick={() => visibility.show({ kind: "worktree", path: worktree.path })}
            >
              Show
            </button>
          </div>
        ))}
      </div>
    </>
  );
}
