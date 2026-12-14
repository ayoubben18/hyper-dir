import { useEffect, useRef, useState } from "react";
import { type AddRequest, type Hideable, type Project, useCommand } from "../core";
import type { Reveal } from "../files/files-panel";
import { AddProject } from "./add-project";
import { ProjectAvatar } from "./avatar";
import { Icon } from "./icons";
import { plural } from "./plural";
import { useShown } from "./shown";
import { headName, WorktreeRow } from "./worktree-row";

type ProjectsPanelProps = {
  adding: boolean;
  onAdding: (adding: boolean) => void;
  /** The folder the core last asked the add card to inspect. */
  addRequest?: AddRequest | null;
  reveal: Reveal | null;
};

export function ProjectsPanel({ adding, onAdding, addRequest, reveal }: ProjectsPanelProps) {
  const state = useShown();
  const refresh = useCommand((c) => c.registryRefresh);
  const hide = useCommand((c) => c.windowViewHide);
  const show = useCommand((c) => c.windowViewShow);

  if (state.status === "loading") return null;
  if (state.status === "error") {
    return <p className="hint">Projects are unavailable: {state.error.message}</p>;
  }
  const { projects } = state.data.registry;
  const hidden = state.data.hiddenProjects.length;
  const shownWorktrees = new Map(state.data.projects.map((p) => [p.path, p.worktrees]));
  const visibility = {
    hide: (target: Hideable) => void hide.run(target),
    show: (target: Hideable) => void show.run(target),
  };
  const failure = hide.error ?? show.error;
  return (
    <div className="side-scroll pms">
      <div className="pm-top">
        <div className="row">
          {!adding && (
            <button type="button" className="btn primary" onClick={() => onAdding(true)}>
              <Icon name="plus" />
              Add project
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
        {failure && (
          <p className="error">
            {failure === hide.error ? "Not hidden" : "Not shown"}: {failure.message}
          </p>
        )}
      </div>
      {adding && (
        <AddProject
          key={addRequest?.at}
          folder={addRequest?.folder}
          onClose={() => onAdding(false)}
        />
      )}
      {projects.map((project) => (
        <ProjectCard
          key={project.path}
          project={project}
          shown={shownWorktrees.get(project.path) ?? null}
          visibility={visibility}
          reveal={reveal}
        />
      ))}
    </div>
  );
}

type ProjectCardProps = {
  /** As registered. */
  project: Project;
  /** Its Worktrees this Window shows; null when it hides the Project. */
  shown: Project["worktrees"] | null;
  visibility: { hide: (target: Hideable) => void; show: (target: Hideable) => void };
  reveal: Reveal | null;
};

function ProjectCard({ project, shown, visibility, reveal }: ProjectCardProps) {
  const card = useRef<HTMLDivElement>(null);
  const [confirming, setConfirming] = useState(false);
  const remove = useCommand((c) => c.registryRemove);

  useEffect(() => {
    if (reveal?.kind === "project" && reveal.path === project.path)
      card.current?.scrollIntoView({ block: "nearest" });
  }, [reveal, project.path]);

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
            <span className="cmd">{project.path}</span>.
          </p>
          <div>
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
          <button type="button" className="btn ghost sm" onClick={() => setConfirming(true)}>
            <Icon name="remove" />
            Remove from list
          </button>
        </div>
      )}
    </div>
  );
}
