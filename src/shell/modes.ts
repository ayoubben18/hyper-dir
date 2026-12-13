import type { IconName } from "./icons";

/** What the sidebar shows; one rail button each. */
export type Mode = "files" | "search" | "changes" | "projects" | "settings";

export const MODES: Record<Mode, { label: string; icon: IconName; keys?: string; empty?: string }> =
  {
    files: { label: "Files", icon: "files" },
    search: {
      label: "Search",
      icon: "search",
      keys: "⌘⇧F",
      empty: "Search arrives with cross-project search.",
    },
    changes: { label: "Changes", icon: "diff" },
    projects: { label: "Projects", icon: "projects" },
    settings: { label: "Settings", icon: "settings", keys: "⌘," },
  };
