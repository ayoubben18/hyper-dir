import { Icon } from "./icons";
import { MODES, type Mode } from "./modes";

type RailProps = {
  mode: Mode | null;
  onMode: (mode: Mode) => void;
  gitOpen: boolean;
  onGit: () => void;
};

export function Rail({ mode, onMode, gitOpen, onGit }: RailProps) {
  const button = (m: Mode) => (
    <RailButton key={m} {...MODES[m]} pressed={mode === m} onClick={() => onMode(m)} />
  );
  return (
    <nav className="rail" aria-label="Projects and panels">
      {(["files", "search", "changes", "projects"] as const).map(button)}
      <div className="rail-sep" />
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
