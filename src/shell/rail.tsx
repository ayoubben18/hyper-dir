import { type Project, registry, useResource } from "../core";
import { ProjectAvatar } from "./avatar";
import { Icon } from "./icons";
import { MODES, type Mode } from "./modes";
import { plural } from "./plural";

type RailProps = {
  mode: Mode | null;
  onMode: (mode: Mode) => void;
  gitOpen: boolean;
  onGit: () => void;
  onProject: (path: string) => void;
};

export function Rail({ mode, onMode, gitOpen, onGit, onProject }: RailProps) {
  const state = useResource(registry);
  const projects = state.status === "ready" ? state.data.projects : [];
  const button = (m: Mode) => (
    <RailButton key={m} {...MODES[m]} pressed={mode === m} onClick={() => onMode(m)} />
  );
  return (
    <nav className="rail" aria-label="Projects and panels">
      {(["files", "search", "changes", "projects"] as const).map(button)}
      <div className="rail-sep" />
      {projects.map((project) => (
        <ProjectButton
          key={project.path}
          project={project}
          onClick={() => onProject(project.path)}
        />
      ))}
      <div className="rail-grow" />
      <RailButton label="Git" icon="git" keys="⌘⇧G" pressed={gitOpen} onClick={onGit} />
      {button("window")}
      {button("settings")}
    </nav>
  );
}

function RailButton({
  label,
  icon,
  keys,
  pressed,
  onClick,
}: (typeof MODES)[Mode] & { pressed: boolean; onClick: () => void }) {
  return (
    <button type="button" className="rb" aria-pressed={pressed} onClick={onClick}>
      <Icon name={icon} />
      <span className="lbl">{label}</span>
      {keys && <kbd>{keys}</kbd>}
    </button>
  );
}

function ProjectButton({ project, onClick }: { project: Project; onClick: () => void }) {
  const words = [
    project.name,
    plural(project.worktrees.length, "worktree"),
    ...(project.missing ? ["folder missing"] : []),
  ].join(", ");
  return (
    <button
      type="button"
      className={project.missing ? "rb off" : "rb"}
      aria-label={words}
      title={words}
      onClick={onClick}
    >
      <ProjectAvatar project={project} />
      <span className="lbl">{project.name}</span>
    </button>
  );
}
