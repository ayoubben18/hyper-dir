import type { IconName } from "./icons";

/** What the sidebar shows; one rail button each. */
export type Mode = "files" | "changes" | "projects" | "settings";

export const MODES: Record<Mode, { label: string; icon: IconName; keys?: string }> = {
  files: { label: "Files", icon: "files" },
  changes: { label: "Changes", icon: "diff" },
  projects: { label: "Projects", icon: "projects" },
  settings: { label: "Settings", icon: "settings", keys: "⌘," },
};
