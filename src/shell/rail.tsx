import { gitStatus, type Project, useResource, windows } from "../core";
import { byWorktree, changedInProjects } from "../git/changes";
import { ProjectAvatar } from "./avatar";
import { Icon } from "./icons";
import { MODES, type Mode } from "./modes";
import { plural } from "./plural";
import { useShown } from "./shown";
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
}: RailProps) {
  const shown = useShown();
  const projects = shown.status === "ready" ? shown.data.projects : [];
  const statuses = useResource(gitStatus);
  const open = useResource(windows);
  const windowCount = open.status === "ready" ? open.data.windows.length : 0;
  const changed = changedInProjects(
    projects,
    byWorktree(statuses.status === "ready" ? statuses.data : null),
  );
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
      {projects.map((project) => (
        <ProjectButton
          key={project.path}
          project={project}
          onClick={() => onProject(project.path)}
        />
      ))}
      <div className="rail-grow" />
      <RailButton label="Git" icon="git" keys="⌘⇧G" pressed={gitOpen} onClick={onGit} />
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

function RailButton({
  label,
  icon,
  keys,
  pressed,
  onClick,
  badge,
  ...data
}: (typeof MODES)[Mode] & {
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
