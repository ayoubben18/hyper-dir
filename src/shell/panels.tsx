import type { AddRequest, TabFile } from "../core";
import { FilesPanel, type Reveal } from "../files/files-panel";
import { ChangesOverview } from "../git/changes-overview";
import { GitStatusPanel } from "../git/git-panel";
import { SearchPanel } from "../search/search-panel";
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
  /** The folder the core last asked the add card to inspect. */
  addRequest: AddRequest | null;
  /** Which Project the Files tree expands and scrolls to. */
  reveal: Reveal | null;
  /** Bumped when a key or menu item asks for the Search field. */
  searchAsked: number;
};

export function Sidebar({
  mode,
  onHide,
  adding,
  onAdding,
  addRequest,
  reveal,
  searchAsked,
}: SidebarProps) {
  const { label, keys } = MODES[mode];
  return (
    <aside className="side" aria-label={label}>
      <PanelHeader title={label} keys={keys} onHide={onHide} />
      {mode === "settings" && <SettingsPanel />}
      {mode === "projects" && (
        <ProjectsPanel adding={adding} onAdding={onAdding} addRequest={addRequest} reveal={null} />
      )}
      {mode === "search" && <SearchPanel asked={searchAsked} />}
      {mode === "changes" && <ChangesOverview />}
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

type GitPanelProps = {
  onHide: () => void;
  /** The Worktree it shows, if any. */
  worktree: string | null;
  /** What the focused Split shows. */
  shown: TabFile | null;
};

export function GitPanel({ onHide, worktree, shown }: GitPanelProps) {
  return (
    <aside className="gitp" aria-label="Git">
      <PanelHeader title="Git" keys="⌘⇧G" onHide={onHide} />
      <GitStatusPanel worktree={worktree} shown={shown} />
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
