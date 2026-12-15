import type { CSSProperties } from "react";
import type { OpenTarget, Registry, Tab, TabFile, WindowView } from "../core";
import { headName } from "../shell/worktree-row";

/** How a Tab or a Split names its file: `project › worktree › folder/ name`. */
export type FileLabel = {
  project: string;
  worktree: string;
  /** The folders above the file, ending in `/`; empty at the Worktree's root. */
  folder: string;
  name: string;
  /** The Project's identity colour slot; null once it left the Registry. */
  colour: number | null;
};

/** Falls back to folder names for a Worktree no longer in the Registry. */
export function labelOf(registry: Registry, { file, project: projectPath }: Tab): FileLabel {
  const project = registry.projects.find((p) => p.path === projectPath);
  const worktree = project?.worktrees.find((w) => w.path === file.worktree);
  const slash = file.path.lastIndexOf("/");
  return {
    project: project?.name ?? baseName(projectPath),
    worktree: worktree ? headName(worktree.head) : baseName(file.worktree),
    folder: file.path.slice(0, slash + 1),
    name: file.path.slice(slash + 1),
    colour: project?.colour ?? null,
  };
}

/** The Tabs the Window draws: those of Worktrees its view shows. */
export function drawnTabs(view: WindowView): Tab[] {
  const shown = new Set(view.shown.flatMap((project) => project.worktrees));
  return view.tabs.filter((tab) => shown.has(tab.file.worktree));
}

/** Sets `--pc` to the Project's identity colour, for a dot or bar. */
export function identityStyle({ colour }: { colour: FileLabel["colour"] }): CSSProperties {
  return { "--pc": colour ? `var(--p${colour})` : "var(--text-3)" } as CSSProperties;
}

export function sameFile(a: TabFile | null, b: TabFile | null): boolean {
  return a?.worktree === b?.worktree && a?.path === b?.path && a !== null;
}

/** One string per (Worktree, path), for React keys. */
export function tabKey({ worktree, path }: TabFile): string {
  return `${worktree}\n${path}`;
}

/** Shows an open Tab in the focused Split, as it is (a Preview tab stays one). */
export function showHere(file: TabFile): OpenTarget {
  return { ...file, line: null, split: "here", keep: false };
}

/** Opens a file as a click in the tree does: the Preview tab, or a kept Tab on a double-click. */
export function openFromList(file: TabFile, keep: boolean): OpenTarget {
  return { ...file, line: null, split: "here", keep };
}

function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** What a Tab's menu or its shortcuts close, relative to one Tab. */
export type Closing = "this" | "others" | "right" | "all";

/** The drawn Tabs `closing` closes, relative to `file`. */
export function tabsClosing(view: WindowView, file: TabFile, closing: Closing): TabFile[] {
  const files = drawnTabs(view).map((tab) => tab.file);
  const at = files.findIndex((each) => sameFile(each, file));
  if (closing === "this") return at < 0 ? [] : [files[at]];
  if (closing === "others") return files.filter((each) => !sameFile(each, file));
  if (closing === "right") return at < 0 ? [] : files.slice(at + 1);
  return files;
}
