// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CoreProvider, type FakeCore, fakeCore, type Registry, type WindowView } from "../core";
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

function renderRail(core: FakeCore, onGroupMade = (_id: number) => {}) {
  render(
    <CoreProvider core={core}>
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
        onGroupMade={onGroupMade}
      />
    </CoreProvider>,
  );
}

test("the rail shows an avatar per shown Project and counts the open Windows", async () => {
  renderRail(
    fakeCore({
      registryGet: () => registered,
      windowViewGet: () => view,
      windowsGet: () => ({
        revision: 1,
        windows: [
          { label: "main", title: "app" },
          { label: "w1", title: "All projects" },
        ],
      }),
    }),
  );

  expect(await screen.findByRole("button", { name: "app, 1 worktree" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^api/ })).toBeNull();
  expect(await screen.findByRole("button", { name: "Window, 2 open" })).toBeTruthy();
});

const project = (path: string, colour: number, group: number | null) => ({
  path,
  name: path.slice(path.lastIndexOf("/") + 1),
  colour,
  missing: false,
  group,
  worktrees: [{ path, head: branch("main"), locked: false, main: true }],
});

/** web, then the Group Talentino (hub, api), then docs. */
const grouped: Registry = {
  revision: 2,
  groups: [{ id: 7, name: "Talentino" }],
  lastGroupId: 7,
  projects: [
    project("/code/web", 1, null),
    project("/code/hub", 2, 7),
    project("/code/api", 3, 7),
    project("/code/docs", 4, null),
  ],
};

const showingAll = (openGroups: number[]): WindowView => ({
  ...view,
  sidebar: { ...view.sidebar, openGroups },
  visibility: {
    projects: { kind: "all", hidden: [] },
    worktrees: { kind: "all", hidden: [] },
  },
  shown: grouped.projects.map((p) => ({ path: p.path, worktrees: [p.path] })),
});

test("a Group is one folder in Registry order that opens and closes in place", async () => {
  const windowViewOpenGroup = vi.fn(() => {
    const opened = { ...showingAll([7]), revision: 2 };
    queueMicrotask(() => core.emit("windowViewChanged", opened));
    return opened;
  });
  const core = fakeCore({
    registryGet: () => grouped,
    windowViewGet: () => showingAll([]),
    windowViewOpenGroup,
  });
  renderRail(core);

  const folder = await screen.findByRole("button", { name: "Talentino, group of 2 projects" });
  expect(folder.getAttribute("aria-expanded")).toBe("false");
  const order = [...document.querySelectorAll("[data-drag-key]")].map((b) =>
    b.getAttribute("data-drag-key"),
  );
  expect(order).toEqual(["p:/code/web", "g:7", "p:/code/docs"]);

  fireEvent.click(folder);
  await waitFor(() => expect(windowViewOpenGroup).toHaveBeenCalledWith(7, true));
  await screen.findByRole("button", { name: "hub, 1 worktree" });
  expect(screen.getByRole("button", { name: "api, 1 worktree" })).toBeTruthy();
  const open = screen.getByRole("button", { name: "Talentino, group of 2 projects" });
  expect(open.getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(open);
  await waitFor(() => expect(windowViewOpenGroup).toHaveBeenLastCalledWith(7, false));
});

test("dropping one Project onto another makes a New group, opens it and asks to rename it", async () => {
  // Lay the buttons out 40px apart, in the order they are drawn.
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    const i = [...document.querySelectorAll("[data-drag-key]")].indexOf(this);
    return { top: i * 40, bottom: i * 40 + 36, left: 0, width: 56 } as DOMRect;
  });
  const made: Registry = {
    ...grouped,
    groups: [...grouped.groups, { id: 8, name: "New group" }],
    lastGroupId: 8,
    projects: [
      { ...grouped.projects[0], group: 8 },
      ...grouped.projects.slice(1, 3),
      { ...grouped.projects[3], group: 8 },
    ],
  };
  const registryGroupCreate = vi.fn(() => made);
  const windowViewOpenGroup = vi.fn(() => showingAll([8]));
  const onGroupMade = vi.fn();
  renderRail(
    fakeCore({
      registryGet: () => grouped,
      windowViewGet: () => showingAll([]),
      registryGroupCreate,
      windowViewOpenGroup,
    }),
    onGroupMade,
  );

  const docs = await screen.findByRole("button", { name: "docs, 1 worktree" });
  fireEvent.pointerDown(docs, { button: 0, clientX: 20, clientY: 98 });
  fireEvent.pointerMove(window, { clientX: 20, clientY: 60 });
  fireEvent.pointerMove(window, { clientX: 20, clientY: 18 });
  expect(screen.getByRole("button", { name: "web, 1 worktree" }).className).toContain("drop-onto");
  fireEvent.pointerUp(window, { clientX: 20, clientY: 18 });
  fireEvent.click(docs);

  await waitFor(() =>
    expect(registryGroupCreate).toHaveBeenCalledWith("New group", ["/code/web", "/code/docs"]),
  );
  await waitFor(() => expect(windowViewOpenGroup).toHaveBeenCalledWith(8, true));
  expect(onGroupMade).toHaveBeenCalledWith(8);
  rect.mockRestore();
});

test("Escape cancels a drag", async () => {
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    const i = [...document.querySelectorAll("[data-drag-key]")].indexOf(this);
    return { top: i * 40, bottom: i * 40 + 36, left: 0, width: 56 } as DOMRect;
  });
  const registryMoveProject = vi.fn(() => grouped);
  renderRail(
    fakeCore({
      registryGet: () => grouped,
      windowViewGet: () => showingAll([]),
      registryMoveProject,
    }),
  );

  const docs = await screen.findByRole("button", { name: "docs, 1 worktree" });
  fireEvent.pointerDown(docs, { button: 0, clientX: 20, clientY: 98 });
  fireEvent.pointerMove(window, { clientX: 20, clientY: 2 });
  expect(document.querySelector(".rail-line")).toBeTruthy();
  fireEvent.keyDown(window, { key: "Escape" });
  expect(document.querySelector(".rail-line")).toBeNull();
  fireEvent.pointerUp(window, { clientX: 20, clientY: 2 });
  expect(registryMoveProject).not.toHaveBeenCalled();
  rect.mockRestore();
});
