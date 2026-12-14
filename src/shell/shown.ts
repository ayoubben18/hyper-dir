import { useMemo } from "react";
import {
  type Hideable,
  type Project,
  type Registry,
  type ResourceState,
  registry,
  useCommand,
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
  return { registry, view, projects, hiddenProjects, hiddenWorktrees };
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

/** Hide and Show in the calling Window; `failure` labels the one that failed, if any. */
export function useVisibility() {
  const hide = useCommand((c) => c.windowViewHide);
  const show = useCommand((c) => c.windowViewShow);
  const error = hide.error ?? show.error;
  return {
    hide: (target: Hideable) => void hide.run(target),
    show: (target: Hideable) => void show.run(target),
    failure: error && `${error === hide.error ? "Not hidden" : "Not shown"}: ${error.message}`,
  };
}
