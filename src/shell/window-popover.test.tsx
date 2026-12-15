// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CoreProvider, fakeCore, type Opening, type Registry, type WindowView } from "../core";
import { WindowPopover } from "./window-popover";

afterEach(cleanup);

const branch = (name: string) => ({ kind: "branch" as const, name });

const registered: Registry = {
  revision: 1,
  groups: [],
  lastGroupId: 0,
  projects: [
    {
      path: "/code/app",
      name: "app",
      colour: 1,
      missing: false,
      group: null,
      worktrees: [
        { path: "/code/app", head: branch("main"), locked: false, main: true },
        { path: "/code/app-feat", head: branch("feat"), locked: false, main: false },
      ],
    },
    {
      path: "/code/api",
      name: "api",
      colour: 2,
      missing: false,
      group: null,
      worktrees: [{ path: "/code/api", head: branch("dev"), locked: false, main: true }],
    },
  ],
};

const reading = { worktree: "/code/app-feat", path: "src/x.ts" };

/** The focused Split reads src/x.ts of app-feat. */
const view: WindowView = {
  revision: 1,
  expanded: {},
  sidebar: { place: { kind: "projects" }, pins: [], recents: [], openGroups: [] },
  tabs: [{ project: "/code/app", file: reading, preview: false }],
  splits: [
    {
      tab: reading,
      top: 1,
      line: null,
      mode: "rendered",
      view: "file",
      against: "all",
      style: null,
    },
  ],
  focused: 0,
  git: { open: false, worktree: null },
  search: {
    open: false,
    query: "",
    namesOnly: false,
    regex: false,
    matchCase: false,
    wholeWord: false,
    scope: { kind: "all" },
  },
  visibility: { projects: { kind: "all", hidden: [] }, worktrees: { kind: "all", hidden: [] } },
  shown: [
    { path: "/code/app", worktrees: ["/code/app", "/code/app-feat"] },
    { path: "/code/api", worktrees: ["/code/api"] },
  ],
};

test("each option opens a Window for its Opening and an open Window is focused on click", async () => {
  const opened: Opening[] = [];
  const windowFocus = vi.fn(() => null);
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => view,
        windowsGet: () => ({
          revision: 1,
          windows: [
            { label: "main", title: "All projects" },
            { label: "w1", title: "app" },
          ],
        }),
        windowOpen: (opening) => {
          opened.push(opening);
          return "w2";
        },
        windowFocus,
      })}
    >
      <WindowPopover onClose={() => {}} />
    </CoreProvider>,
  );

  fireEvent.click(await screen.findByRole("button", { name: /^Everything/ }));
  fireEvent.click(screen.getByRole("button", { name: /^This project/ }));
  fireEvent.click(screen.getByRole("button", { name: /^This worktree/ }));
  fireEvent.click(screen.getByRole("button", { name: /^This file/ }));
  const openChosen = screen.getByRole("button", { name: "Tick projects to open together" });
  expect((openChosen as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox", { name: "api" }));
  expect(screen.getByRole("button", { name: "Open 1 project in a new window" })).toBeTruthy();
  fireEvent.click(screen.getByRole("checkbox", { name: "app" }));
  fireEvent.click(screen.getByRole("button", { name: "Open 2 projects in a new window" }));
  await waitFor(() => expect(opened).toHaveLength(5));
  expect(opened).toEqual([
    { kind: "everything" },
    { kind: "project", path: "/code/app" },
    { kind: "worktree", path: "/code/app-feat" },
    { kind: "file", worktree: "/code/app-feat", path: "src/x.ts" },
    { kind: "projects", paths: ["/code/api", "/code/app"] },
  ]);

  fireEvent.click(await screen.findByRole("button", { name: "app" }));
  await waitFor(() => expect(windowFocus).toHaveBeenCalledWith("w1"));
});
