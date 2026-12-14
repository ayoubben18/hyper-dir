// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { CoreProvider, fakeCore, type Registry, type WindowView } from "../core";
import { Rail } from "./rail";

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

/** Hides the Project api and the Worktree app-feat. */
const view: WindowView = {
  revision: 1,
  expanded: {},
  sidebar: { place: { kind: "projects" }, pins: [], recents: [], openGroups: [] },
  tabs: [],
  splits: [
    { tab: null, top: 1, line: null, mode: "rendered", view: "file", against: "all", style: null },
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
  visibility: {
    projects: { kind: "all", hidden: ["/code/api"] },
    worktrees: { kind: "all", hidden: ["/code/app-feat"] },
  },
  shown: [{ path: "/code/app", worktrees: ["/code/app"] }],
};

test("the rail shows an avatar per shown Project and counts the open Windows", async () => {
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => view,
        windowsGet: () => ({
          revision: 1,
          windows: [
            { label: "main", title: "app" },
            { label: "w1", title: "All projects" },
          ],
        }),
      })}
    >
      <Rail
        mode={null}
        onMode={() => {}}
        searchOpen={false}
        onSearch={() => {}}
        gitOpen={false}
        onGit={() => {}}
        popover={false}
        onPopover={() => {}}
        onProject={() => {}}
      />
    </CoreProvider>,
  );

  expect(await screen.findByRole("button", { name: "app, 1 worktree" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^api/ })).toBeNull();
  expect(await screen.findByRole("button", { name: "Window, 2 open" })).toBeTruthy();
});
