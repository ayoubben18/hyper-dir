// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import {
  type Change,
  CoreProvider,
  fakeCore,
  type GitStatus,
  type OpenTarget,
  type Registry,
  type WindowView,
} from "../core";
import { ChangesOverview } from "./changes-overview";
import { GitStatusPanel } from "./git-panel";

afterEach(cleanup);

const branch = (name: string) => ({ kind: "branch" as const, name });

const registered: Registry = {
  revision: 1,
  projects: [
    {
      path: "/code/api",
      name: "api",
      colour: 2,
      missing: false,
      worktrees: [{ path: "/code/api", head: branch("dev"), locked: false, main: true }],
    },
    {
      path: "/code/app",
      name: "app",
      colour: 1,
      missing: false,
      worktrees: [
        { path: "/code/app", head: branch("main"), locked: false, main: true },
        { path: "/code/app-feat", head: branch("feat"), locked: false, main: false },
      ],
    },
  ],
};

const change = (path: string, letter: Change["letter"]): Change => ({
  path,
  from: null,
  letter,
  lines: null,
  staged: null,
  unstaged: { letter, lines: null },
});

const statusOf = (project: string, worktree: string, changes: Change[]): GitStatus => ({
  project,
  worktree,
  revision: 1,
  checked: null,
  status: { head: branch("main"), upstream: null, changes, total: changes.length },
  operation: null,
  commits: [],
});

const view: WindowView = {
  revision: 1,
  projects: {},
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
  visibility: { projects: { kind: "all", hidden: [] }, worktrees: { kind: "all", hidden: [] } },
  shown: [
    { path: "/code/api", worktrees: ["/code/api"] },
    { path: "/code/app", worktrees: ["/code/app", "/code/app-feat"] },
  ],
};

function renderOverview() {
  const opened: OpenTarget[] = [];
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => view,
    gitStatusGet: () => ({
      revision: 1,
      worktrees: [
        statusOf("/code/app", "/code/app", [change("src/a.ts", "M"), change("gone.ts", "D")]),
        statusOf("/code/app", "/code/app-feat", []),
        statusOf("/code/api", "/code/api", [change("x.ts", "?")]),
      ],
    }),
    windowViewOpen: (target) => {
      opened.push(target);
      return view;
    },
  });
  const { container } = render(
    <CoreProvider core={core}>
      <ChangesOverview />
    </CoreProvider>,
  );
  return { opened, container };
}

test("the Changes overview groups changed Worktrees by Project in Registry order, clean ones last", async () => {
  const { container } = renderOverview();

  await screen.findByText("3 changed files in 2 worktrees.");
  const groups = [...container.querySelectorAll(".cg")].map((group) => group.textContent);
  expect(groups).toHaveLength(2);
  expect(groups[0]).toContain("api");
  expect(groups[0]).toContain("x.ts");
  expect(groups[1]).toContain("a.ts");
  expect(groups[1]).not.toContain("feat");
  const clean = screen.getByText("Clean: app › feat.");
  expect(container.querySelector(".changes")?.lastElementChild).toBe(clean);
});

test("clicking a change opens its whole Diff as a tree click opens a file, a deleted one too", async () => {
  const { opened } = renderOverview();

  fireEvent.click(await screen.findByRole("button", { name: /a\.ts/ }));
  fireEvent.click(screen.getByRole("button", { name: /gone\.ts/ }));

  const diff = { line: null, where: "here", keep: false, view: "diff", against: "all" };
  await waitFor(() =>
    expect(opened).toEqual([
      { worktree: "/code/app", path: "src/a.ts", ...diff },
      { worktree: "/code/app", path: "gone.ts", ...diff },
    ]),
  );
});

test("the Git panel without a Worktree asks for one", async () => {
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => view,
        gitStatusGet: () => ({ revision: 1, worktrees: [] }),
      })}
    >
      <GitStatusPanel worktree={null} shown={null} />
    </CoreProvider>,
  );

  expect(
    await screen.findByText("Open a file or pick a worktree in Files to see its git status."),
  ).toBeTruthy();
});

test("Changes says it is watching, with the oldest check of the Worktrees it lists on hover", async () => {
  const now = Date.now() / 1000;
  const checkedAt = (status: GitStatus, ago: number): GitStatus => ({
    ...status,
    checked: now - ago,
  });
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => view,
        gitStatusGet: () => ({
          revision: 1,
          worktrees: [
            checkedAt(statusOf("/code/app", "/code/app", [change("a.ts", "M")]), 420),
            checkedAt(statusOf("/code/app", "/code/app-feat", []), 180),
            checkedAt(statusOf("/code/api", "/code/api", []), 200),
            // Left the Registry; its status lingers.
            checkedAt(statusOf("/code/gone", "/code/gone", []), 1),
          ],
        }),
      })}
    >
      <ChangesOverview />
    </CoreProvider>,
  );

  // Status is recomputed on every change on disk, so a check long ago means nothing changed.
  const line = await screen.findByText("Watching for changes");
  expect(line.closest(".watch")?.getAttribute("title")).toBe(
    "Watching every worktree for changes on disk. Last checked 7 min ago.",
  );
});
