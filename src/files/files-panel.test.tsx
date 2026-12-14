// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, expect, test, vi } from "vitest";
import { CoreProvider, fakeCore, type Registry, type WindowView } from "../core";
import { FilesPanel } from "./files-panel";

afterEach(cleanup);

// happy-dom lays nothing out; the tree's virtual list draws only the rows that fit its height.
const clientHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientHeight");
beforeAll(() => {
  Object.defineProperty(HTMLElement.prototype, "clientHeight", {
    configurable: true,
    get: () => 600,
  });
});
afterAll(() => {
  if (clientHeight) Object.defineProperty(HTMLElement.prototype, "clientHeight", clientHeight);
});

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
      path: "/code/web",
      name: "web",
      colour: 2,
      missing: false,
      group: null,
      worktrees: [{ path: "/code/web", head: branch("main"), locked: false, main: true }],
    },
    {
      path: "/code/api",
      name: "api",
      colour: 3,
      missing: false,
      group: null,
      worktrees: [{ path: "/code/api", head: branch("dev"), locked: false, main: true }],
    },
  ],
};

/** app expanded; hides the Worktree app-feat and the Project web, `shown` as the core resolves it. */
const view: WindowView = {
  revision: 1,
  projects: { "/code/app": { open: true, folders: {} } },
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
    projects: { kind: "all", hidden: ["/code/web"] },
    worktrees: { kind: "all", hidden: ["/code/app-feat"] },
  },
  shown: [
    { path: "/code/app", worktrees: ["/code/app"] },
    { path: "/code/api", worktrees: ["/code/api"] },
  ],
};

test("the tree draws only what the Window shows, and its Hide and Show act on this Window", async () => {
  const windowViewHide = vi.fn(() => view);
  const windowViewShow = vi.fn(() => view);
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => view,
        windowViewHide,
        windowViewShow,
      })}
    >
      <FilesPanel reveal={null} />
    </CoreProvider>,
  );

  await screen.findByRole("button", { name: "Hide api" });
  expect(screen.getByRole("button", { name: "Hide app" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Hide web" })).toBeNull();
  expect(screen.getByText("feat is hidden")).toBeTruthy();
  expect(screen.queryByText("web")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Hide api" }));
  await waitFor(() =>
    expect(windowViewHide).toHaveBeenCalledWith({ kind: "project", path: "/code/api" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Show" }));
  await waitFor(() =>
    expect(windowViewShow).toHaveBeenCalledWith({ kind: "worktree", path: "/code/app-feat" }),
  );

  fireEvent.click(screen.getByRole("button", { name: /Hidden projects \(1\)/ }));
  expect(screen.getByText("web")).toBeTruthy();
  fireEvent.click(screen.getAllByRole("button", { name: "Show" })[1]);
  await waitFor(() =>
    expect(windowViewShow).toHaveBeenCalledWith({ kind: "project", path: "/code/web" }),
  );
});

test("arrow keys move focus row by row; Left climbs to the parent, then collapses it", async () => {
  const listed = {
    ...view,
    projects: { "/code/app": { open: true, folders: { "/code/app": ["", "src"] } } },
  };
  const windowViewExpand = vi.fn(() => listed);
  const entries: Record<string, { name: string; kind: "folder" | "file" }[]> = {
    "": [
      { name: "src", kind: "folder" },
      { name: "a.json", kind: "file" },
      { name: "b.json", kind: "file" },
    ],
    src: [{ name: "main.ts", kind: "file" }],
  };
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => listed,
        windowViewExpand,
        folderList: (_worktree, folder) => ({
          revision: 1,
          entries: entries[folder].map((e) => ({ ...e, ignored: false })),
        }),
      })}
    >
      <FilesPanel reveal={null} />
    </CoreProvider>,
  );

  const a = await screen.findByRole("button", { name: "a.json" });
  a.focus();
  fireEvent.keyDown(a, { key: "ArrowDown" });
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "b.json" }));
  fireEvent.keyDown(document.activeElement as Element, { key: "ArrowUp" });
  fireEvent.keyDown(document.activeElement as Element, { key: "ArrowUp" });
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "main.ts" }));

  fireEvent.keyDown(document.activeElement as Element, { key: "ArrowLeft" });
  const src = screen.getByRole("button", { name: "src" });
  expect(document.activeElement).toBe(src);
  fireEvent.keyDown(src, { key: "ArrowLeft" });
  await waitFor(() => expect(windowViewExpand).toHaveBeenCalledWith("/code/app", "src", false));
});

test("a clicked row takes focus, and keys that land on the list move from it", async () => {
  const listed = {
    ...view,
    projects: { "/code/app": { open: true, folders: { "/code/app": [""] } } },
  };
  render(
    <CoreProvider
      core={fakeCore({
        registryGet: () => registered,
        windowViewGet: () => listed,
        windowViewOpen: () => listed,
        folderList: () => ({
          revision: 1,
          entries: ["a.json", "b.json", "c.json"].map((name) => ({
            name,
            kind: "file" as const,
            ignored: false,
          })),
        }),
      })}
    >
      <FilesPanel reveal={null} />
    </CoreProvider>,
  );

  // WebKit does not focus a clicked button, so the row must take focus itself.
  const a = await screen.findByRole("button", { name: "a.json" });
  fireEvent.click(a);
  expect(document.activeElement).toBe(a);
  fireEvent.keyDown(a, { key: "ArrowDown" });
  const b = screen.getByRole("button", { name: "b.json" });
  expect(document.activeElement).toBe(b);

  // With focus on the list itself (where WebKit may leave it), keys still step from the row.
  const list = b.closest(".ftree") as HTMLElement;
  list.focus();
  fireEvent.keyDown(list, { key: "ArrowDown" });
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "c.json" }));
});
