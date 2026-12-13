import type {
  Entry,
  Folder,
  FolderArgs,
  Project,
  ResourceState,
  WindowView,
  Worktree,
} from "../core";

/** One line of the flattened tree: Projects → Worktrees → folders and files. */
export type Row =
  | { kind: "project"; key: string; project: Project; open: boolean }
  | { kind: "worktree"; key: string; worktree: Worktree; open: boolean }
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
export function shownFolders(projects: Project[], view: WindowView): FolderArgs[] {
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

export function treeRows(projects: Project[], view: WindowView, listing: Listing): Row[] {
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
