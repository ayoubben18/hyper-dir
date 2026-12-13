import { useMemo } from "react";
import {
  type Project,
  type Registry,
  type ResourceState,
  registry,
  useResource,
  type WindowView,
  type Worktree,
  windowView,
} from "../core";

/** What this Window shows of the Registry, read from its view's resolved `shown`. */
export type Shown = {
  registry: Registry;
  view: WindowView;
  /** In Registry order, each with only its shown Worktrees. */
  projects: Project[];
  /** Registered Projects this Window hides. */
  hiddenProjects: Project[];
  /** By shown Project path: its hidden Worktrees. */
  hiddenWorktrees: Map<string, Worktree[]>;
  /** Every shown Worktree's path. */
  worktrees: Set<string>;
};

export function shownIn(registry: Registry, view: WindowView): Shown {
  const byPath = new Map(view.shown.map((project) => [project.path, new Set(project.worktrees)]));
  const projects: Project[] = [];
  const hiddenProjects: Project[] = [];
  const hiddenWorktrees = new Map<string, Worktree[]>();
  for (const project of registry.projects) {
    const shown = byPath.get(project.path);
    if (!shown) {
      hiddenProjects.push(project);
      continue;
    }
    projects.push({ ...project, worktrees: project.worktrees.filter((w) => shown.has(w.path)) });
    const hidden = project.worktrees.filter((w) => !shown.has(w.path));
    if (hidden.length > 0) hiddenWorktrees.set(project.path, hidden);
  }
  const worktrees = new Set(view.shown.flatMap((project) => project.worktrees));
  return { registry, view, projects, hiddenProjects, hiddenWorktrees, worktrees };
}

/** The Registry and this Window's view, read together as what the Window shows. */
export function useShown(): ResourceState<Shown> {
  const projects = useResource(registry);
  const view = useResource(windowView);
  return useMemo(() => {
    if (projects.status === "error") return projects;
    if (view.status === "error") return view;
    if (projects.status !== "ready" || view.status !== "ready") return { status: "loading" };
    return { status: "ready", data: shownIn(projects.data, view.data) };
  }, [projects, view]);
}
