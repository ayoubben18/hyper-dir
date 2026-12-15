import { useMemo, useState } from "react";
import type { AddRequest } from "../core";
import type { Reveal } from "../files/files-panel";
import type { Mode } from "./modes";

/**
 * What the sidebar shows and where it points; null while it is hidden. Only the panel shown
 * carries a target, so leaving a panel drops its reveal and its add card.
 */
export type Navigation =
  | { mode: "files"; reveal: Reveal | null }
  | { mode: "projects"; adding: AddCard | null; reveal: string | null; renaming: number | null }
  | { mode: "changes" }
  | { mode: "settings" };

/** The Projects panel's add card, on the folder the core asked about, if any. */
export type AddCard = { request: AddRequest | null };

/** Changes the sidebar by intent; each one sets the whole Navigation. */
export type Navigate = {
  /** A rail button: shows `mode`, or hides the sidebar when it already shows it. */
  toggle: (mode: Mode) => void;
  show: (mode: Mode) => void;
  hide: () => void;
  /** The Projects panel with the add card open, on `request`'s folder when given. */
  addProject: (request?: AddRequest) => void;
  closeAddCard: () => void;
  /** The Files panel, scrolled to `reveal`'s folder once its Worktree's tree shows. */
  revealInFiles: (reveal: Reveal) => void;
  /** The Projects panel, scrolled to the card of the Project at `path`. */
  revealProject: (path: string) => void;
  /** The Projects panel, renaming the Group `id`. */
  renameGroup: (id: number) => void;
};

function opened(mode: Mode): Navigation {
  if (mode === "files") return { mode, reveal: null };
  if (mode === "projects") return { mode, adding: null, reveal: null, renaming: null };
  return { mode };
}

/** One Window's sidebar navigation; it opens on Files. */
export function useNavigation(): [Navigation | null, Navigate] {
  const [navigation, setNavigation] = useState<Navigation | null>(opened("files"));
  const navigate = useMemo<Navigate>(
    () => ({
      toggle: (mode) => setNavigation((now) => (now?.mode === mode ? null : opened(mode))),
      show: (mode) => setNavigation(opened(mode)),
      hide: () => setNavigation(null),
      addProject: (request) =>
        setNavigation({
          mode: "projects",
          adding: { request: request ?? null },
          reveal: null,
          renaming: null,
        }),
      closeAddCard: () =>
        setNavigation((now) => (now?.mode === "projects" ? { ...now, adding: null } : now)),
      revealInFiles: (reveal) => setNavigation({ mode: "files", reveal }),
      revealProject: (path) =>
        setNavigation({ mode: "projects", adding: null, reveal: path, renaming: null }),
      renameGroup: (id) =>
        setNavigation({ mode: "projects", adding: null, reveal: null, renaming: id }),
    }),
    [],
  );
  return [navigation, navigate];
}
