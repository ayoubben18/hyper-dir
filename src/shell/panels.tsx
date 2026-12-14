import type { TabFile } from "../core";
import { FilesPanel } from "../files/files-panel";
import type { Places } from "../files/places";
import { ChangesOverview } from "../git/changes-overview";
import { GitStatusPanel } from "../git/git-panel";
import { Icon } from "./icons";
import { GIT, MODES } from "./modes";
import type { Navigate, Navigation } from "./navigation";
import { ProjectsPanel } from "./projects-panel";
import { SettingsPanel } from "./settings-panel";

type SidebarProps = {
  navigation: Navigation;
  navigate: Navigate;
  /** The Files panel's place and its Back and Forward. */
  places: Places;
};

export function Sidebar({ navigation, navigate, places }: SidebarProps) {
  const { label, keys } = MODES[navigation.mode];
  return (
    <aside className="side" aria-label={label}>
      <PanelHeader title={label} keys={keys} onHide={navigate.hide} />
      {navigation.mode === "settings" && <SettingsPanel />}
      {navigation.mode === "projects" && (
        <ProjectsPanel
          adding={navigation.adding}
          reveal={navigation.reveal}
          renaming={navigation.renaming}
          onAddProject={() => navigate.addProject()}
          onCloseAddCard={navigate.closeAddCard}
          onAdded={navigate.revealProject}
        />
      )}
      {navigation.mode === "changes" && <ChangesOverview />}
      {navigation.mode === "files" && (
        <>
          <FilesPanel reveal={navigation.reveal} places={places} />
          <button type="button" className="btn side-action" onClick={() => navigate.addProject()}>
            <Icon name="plus" />
            Add project
          </button>
        </>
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
    <aside className="gitp" aria-label={GIT.label}>
      <PanelHeader title={GIT.label} keys={GIT.keys} onHide={onHide} />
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
