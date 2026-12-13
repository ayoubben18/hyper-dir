import type {
  Entry,
  Folder,
  FolderArgs,
  Project,
  ResourceState,
  WindowView,
  Worktree,
} from "../core";
import type { Shown } from "../shell/shown";

/**
 * One line of the flattened tree: shown Projects → Worktrees → folders and files, then the
 * Hidden projects section.
 */
export type Row =
  | { kind: "project"; key: string; project: Project; open: boolean }
  | { kind: "worktree"; key: string; worktree: Worktree; open: boolean }
  | { kind: "hiddenWorktree"; key: string; worktree: Worktree }
  | { kind: "hiddenHeader"; key: string; count: number; open: boolean }
  | { kind: "hiddenProject"; key: string; project: Project }
  | {
      kind: "entry";
      key: string;
      worktree: string;
      /** Relative to the Worktree, with `/`. */
      path: string;
      entry: Entry;
      depth: number;
      open: boolean;
    }
  | { kind: "note"; key: string; depth: number; text: string };

export type Listing = (args: FolderArgs) => ResourceState<Folder> | undefined;

/** Every folder whose entries show: expanded, with each ancestor up to its Worktree's row expanded, under an expanded Project. */
export function shownFolders({ projects, view }: Shown): FolderArgs[] {
  return projects.flatMap((project) =>
    projectOpen(project, view)
      ? project.worktrees.flatMap((worktree) => {
          const expanded = expandedIn(view, project, worktree);
          return [...expanded]
            .filter((folder) => shown(folder, expanded))
            .map((folder) => ({ worktree: worktree.path, folder }));
        })
      : [],
  );
}

/** `hiddenOpen`: the Hidden projects section is expanded. */
export function treeRows(shown: Shown, listing: Listing, hiddenOpen: boolean): Row[] {
  const { projects, view } = shown;
  const rows: Row[] = [];
  const addFolder = (worktree: string, folder: string, depth: number, expanded: Set<string>) => {
    const state = listing({ worktree, folder });
    if (state?.status === "error") {
      const text = `Not listed: ${state.error.message}`;
      rows.push({ kind: "note", key: `n:${worktree}\n${folder}`, depth, text });
    }
    if (state?.status !== "ready") return;
    for (const entry of state.data.entries) {
      const path = folder ? `${folder}/${entry.name}` : entry.name;
      const open = entry.kind === "folder" && expanded.has(path);
      rows.push({
        kind: "entry",
        key: `e:${worktree}\n${path}`,
        worktree,
        path,
        entry,
        depth,
        open,
      });
      if (open) addFolder(worktree, path, depth + 1, expanded);
    }
  };

  if (projects.length === 0) {
    const text = "No projects are shown. Add one, or show a hidden project below.";
    rows.push({ kind: "note", key: "n:none", depth: 0, text });
  }
  for (const project of projects) {
    const open = projectOpen(project, view);
    rows.push({ kind: "project", key: `p:${project.path}`, project, open });
    if (!open) continue;
    for (const worktree of project.worktrees) {
      const expanded = expandedIn(view, project, worktree);
      const worktreeOpen = expanded.has("");
      rows.push({ kind: "worktree", key: `w:${worktree.path}`, worktree, open: worktreeOpen });
      if (worktreeOpen) addFolder(worktree.path, "", 2, expanded);
    }
    for (const worktree of shown.hiddenWorktrees.get(project.path) ?? []) {
      rows.push({ kind: "hiddenWorktree", key: `hw:${worktree.path}`, worktree });
    }
  }
  const hidden = shown.hiddenProjects;
  if (hidden.length === 0) return rows;
  rows.push({ kind: "hiddenHeader", key: "h", count: hidden.length, open: hiddenOpen });
  if (!hiddenOpen) return rows;
  const text = "Left out of the tree, tabs and search. Git still tracks them.";
  rows.push({ kind: "note", key: "n:hidden", depth: 1, text });
  for (const project of hidden) {
    rows.push({ kind: "hiddenProject", key: `hp:${project.path}`, project });
  }
  return rows;
}

function projectOpen(project: Project, view: WindowView): boolean {
  return !project.missing && (view.projects[project.path]?.open ?? false);
}

function expandedIn(view: WindowView, project: Project, worktree: Worktree): Set<string> {
  return new Set(view.projects[project.path]?.folders[worktree.path] ?? []);
}

function shown(folder: string, expanded: Set<string>): boolean {
  if (!expanded.has("")) return false;
  const parts = folder.split("/");
  return parts.every((_, i) => expanded.has(parts.slice(0, i + 1).join("/")));
}
