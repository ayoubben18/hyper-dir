import { Icon } from "./icons";
import { MODES, type Mode } from "./modes";
import { SettingsPanel } from "./settings-panel";

export function Sidebar({ mode, onHide }: { mode: Mode; onHide: () => void }) {
  const { label, keys, empty } = MODES[mode];
  return (
    <aside className="side" aria-label={label}>
      <PanelHeader title={label} keys={keys} onHide={onHide} />
      {mode === "settings" ? <SettingsPanel /> : <p className="hint">{empty}</p>}
    </aside>
  );
}

export function GitPanel({ onHide }: { onHide: () => void }) {
  return (
    <aside className="gitp" aria-label="Git">
      <PanelHeader title="Git" keys="⌘⇧G" onHide={onHide} />
      <p className="hint">The Git panel fills in with git status.</p>
    </aside>
  );
}

function PanelHeader({
  title,
  keys,
  onHide,
}: {
  title: string;
  keys?: string;
  onHide: () => void;
}) {
  return (
    <div className="side-h">
      <h2>{title}</h2>
      {keys && <kbd>{keys}</kbd>}
      <button type="button" className="btn ghost sm" onClick={onHide}>
        <Icon name="x" />
        Hide
      </button>
    </div>
  );
}
