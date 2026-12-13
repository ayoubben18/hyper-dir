import { useEffect, useRef, useState } from "react";
import { type Project, registry, useCommand, useResource } from "../core";
import { AddProject } from "./add-project";
import { ProjectAvatar } from "./avatar";
import { Icon } from "./icons";
import { plural } from "./plural";
import { WorktreeRow } from "./worktree-row";

/** A request to bring one Project's card into view; a new object for every request. */
export type Reveal = { path: string };

type ProjectsPanelProps = {
  adding: boolean;
  onAdding: (adding: boolean) => void;
  reveal: Reveal | null;
};

export function ProjectsPanel({ adding, onAdding, reveal }: ProjectsPanelProps) {
  const state = useResource(registry);
  const refresh = useCommand((c) => c.registryRefresh);

  if (state.status === "loading") return null;
  if (state.status === "error") {
    return <p className="hint">Projects are unavailable: {state.error.message}</p>;
  }
  const { projects } = state.data;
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
          {plural(projects.length, "project")} registered. Removing one takes it off this list; its
          files stay on disk.
        </small>
        {refresh.error && <p className="error">Not refreshed: {refresh.error.message}</p>}
      </div>
      {adding && <AddProject onClose={() => onAdding(false)} />}
      {projects.map((project) => (
        <ProjectCard key={project.path} project={project} reveal={reveal} />
      ))}
    </div>
  );
}

function ProjectCard({ project, reveal }: { project: Project; reveal: Reveal | null }) {
  const card = useRef<HTMLDivElement>(null);
  const [confirming, setConfirming] = useState(false);
  const remove = useCommand((c) => c.registryRemove);

  useEffect(() => {
    if (reveal?.path === project.path) card.current?.scrollIntoView({ block: "nearest" });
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
      </div>
      {project.worktrees.map((worktree) => (
        <WorktreeRow key={worktree.path} worktree={worktree} />
      ))}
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
