import { FilesPanel, type Reveal } from "../files/files-panel";
import { Icon } from "./icons";
import { MODES, type Mode } from "./modes";
import { ProjectsPanel } from "./projects-panel";
import { SettingsPanel } from "./settings-panel";

type SidebarProps = {
  mode: Mode;
  onHide: () => void;
  /** Whether the Projects panel shows the add card; `onAdding(true)` also opens that panel. */
  adding: boolean;
  onAdding: (adding: boolean) => void;
  /** Which Project the Files tree expands and scrolls to. */
  reveal: Reveal | null;
};

export function Sidebar({ mode, onHide, adding, onAdding, reveal }: SidebarProps) {
  const { label, keys, empty } = MODES[mode];
  return (
    <aside className="side" aria-label={label}>
      <PanelHeader title={label} keys={keys} onHide={onHide} />
      {mode === "settings" && <SettingsPanel />}
      {mode === "projects" && <ProjectsPanel adding={adding} onAdding={onAdding} reveal={null} />}
      {empty && <p className="hint">{empty}</p>}
      {mode === "files" && <FilesPanel reveal={reveal} />}
      {mode === "files" && (
        <button type="button" className="btn side-action" onClick={() => onAdding(true)}>
          <Icon name="plus" />
          Add project
        </button>
      )}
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
