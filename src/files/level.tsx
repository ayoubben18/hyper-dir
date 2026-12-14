import type { KeyboardEvent, RefObject } from "react";
import type { GitStatus, Place, Project, Worktree } from "../core";
import { Icon } from "../shell/icons";
import type { Shown } from "../shell/shown";

/** What every level of the Files panel is drawn from. */
export type LevelProps = {
  shown: Shown;
  /** By Worktree path. */
  statuses: Map<string, GitStatus>;
  filter: Filter;
  /** Moves the panel; going to a Worktree also picks it for the Git panel. */
  goTo: (place: Place) => void;
};

/** The current level's filter: its text, and the field `/` focuses. */
export type Filter = {
  text: string;
  set: (text: string) => void;
  field: RefObject<HTMLInputElement | null>;
};

/** The place, with what it names looked up in what the Window shows. */
export type At =
  | { kind: "projects" }
  | { kind: "project"; project: Project }
  | { kind: "worktree"; project: Project; worktree: Worktree };

/** A place the Window does not show reads as the Projects (the core moves there too). */
export function resolve(shown: Shown, place: Place): At {
  if (place.kind === "project") {
    const project = shown.projects.find((p) => p.path === place.path);
    if (project) return { kind: "project", project };
  }
  if (place.kind === "worktree") {
    const found = findWorktree(shown, place.path);
    if (found) return { kind: "worktree", ...found };
  }
  return { kind: "projects" };
}

/** A shown Worktree and its Project. */
export function findWorktree(
  shown: Shown,
  path: string,
): { project: Project; worktree: Worktree } | undefined {
  for (const project of shown.projects) {
    const worktree = project.worktrees.find((w) => w.path === path);
    if (worktree) return { project, worktree };
  }
  return undefined;
}

export const ROW = ".fp-row:not(:disabled)";

export function FilterField({ filter, placeholder }: { filter: Filter; placeholder: string }) {
  const intoList = (from: HTMLElement) =>
    from.closest(".fp-level")?.querySelector<HTMLElement>(`${ROW}, .ftree .tr`)?.focus();
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape") {
      if (filter.text) filter.set("");
      else intoList(event.currentTarget);
    } else if (event.key === "ArrowDown" || event.key === "Enter") {
      intoList(event.currentTarget);
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <label className="fp-filter">
      <Icon name="search" />
      <input
        ref={filter.field}
        type="text"
        value={filter.text}
        placeholder={placeholder}
        aria-label={placeholder}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => filter.set(event.target.value)}
        onKeyDown={onKeyDown}
      />
      {filter.text ? (
        <button
          type="button"
          className="fp-clear"
          aria-label="Clear filter"
          onClick={() => {
            filter.set("");
            filter.field.current?.focus();
          }}
        >
          <Icon name="x" />
        </button>
      ) : (
        <kbd>/</kbd>
      )}
    </label>
  );
}

/**
 * Keys on a list level's rows: ↑ ↓ step, → opens (or goes into) the row, ← closes an open
 * row, else goes `up` a level.
 */
export function onListKey(event: KeyboardEvent<HTMLElement>, up: () => void) {
  const row = (event.target as Element).closest<HTMLElement>(".fp-row");
  if (!row) return;
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>(ROW)];
  const at = rows.indexOf(row);
  const open = row.getAttribute("aria-expanded") === "true";
  if (event.key === "ArrowDown") rows[at + 1]?.focus();
  else if (event.key === "ArrowUp") rows[at - 1]?.focus();
  else if (event.key === "ArrowRight") open ? rows[at + 1]?.focus() : row.click();
  else if (event.key === "ArrowLeft") open ? row.click() : up();
  else return;
  event.preventDefault();
}
