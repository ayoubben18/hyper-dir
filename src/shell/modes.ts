import type { IconName } from "./icons";

/** What the sidebar shows; one rail button each. */
export type Mode = "files" | "changes" | "projects" | "settings";

/** How a panel is named and opened: its rail button and its header. */
export type PanelLabel = { label: string; icon: IconName; keys?: string };

export const MODES: Record<Mode, PanelLabel> = {
  files: { label: "Files", icon: "files" },
  changes: { label: "Changes", icon: "diff" },
  projects: { label: "Projects", icon: "projects" },
  settings: { label: "Settings", icon: "settings", keys: "⌘," },
};

/** The Git panel, beside the reading area rather than in the sidebar. */
export const GIT = { label: "Git", icon: "git", keys: "⌘⇧G" } as const satisfies PanelLabel;
