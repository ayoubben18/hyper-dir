import type { IconName } from "./icons";

/** What the sidebar shows; one rail button each. */
export type Mode = "files" | "search" | "changes" | "projects" | "window" | "settings";

export const MODES: Record<Mode, { label: string; icon: IconName; keys?: string; empty?: string }> =
  {
    files: { label: "Files", icon: "files", empty: "Files arrive with the file reader." },
    search: {
      label: "Search",
      icon: "search",
      keys: "⌘⇧F",
      empty: "Search arrives with cross-project search.",
    },
    changes: { label: "Changes", icon: "diff", empty: "Changes arrive with git status." },
    projects: {
      label: "Projects",
      icon: "projects",
      empty: "Projects arrive with the project registry.",
    },
    window: {
      label: "Window",
      icon: "window",
      keys: "⌘N",
      empty: "More Windows arrive with window views.",
    },
    settings: { label: "Settings", icon: "settings", keys: "⌘," },
  };
