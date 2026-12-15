// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, expect, test, vi } from "vitest";
import {
  CoreProvider,
  fakeCore,
  type Place,
  type Registry,
  useResource,
  type WindowView,
  windowView,
} from "../core";
import { FilesPanel } from "./files-panel";
import { usePlaces } from "./places";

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

/** Hides the Worktree app-feat and the Project web, `shown` as the core resolves it. */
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
    projects: { kind: "all", hidden: ["/code/web"] },
    worktrees: { kind: "all", hidden: ["/code/app-feat"] },
  },
  shown: [
    { path: "/code/app", worktrees: ["/code/app"] },
    { path: "/code/api", worktrees: ["/code/api"] },
  ],
};

/** The panel as the Shell mounts it, its Back and Forward following the view's place. */
function Panel() {
  const view = useResource(windowView);
  const places = usePlaces(view.status === "ready" ? view.data.sidebar.place : null);
  return <FilesPanel reveal={null} places={places} />;
}

type Seed = Parameters<typeof fakeCore>[0];

/** Renders the panel over `start`; `windowViewGo` moves the place as the core would. */
function mount(start: WindowView, seed: Seed = {}) {
  let now = start;
  const windowViewGo = vi.fn((place: Place) => {
    now = { ...now, revision: now.revision + 1, sidebar: { ...now.sidebar, place } };
    queueMicrotask(() => core.emit("windowViewChanged", now));
    return now;
  });
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => now,
    windowViewGit: () => now,
    windowViewGo,
    ...seed,
  });
  render(
    <CoreProvider core={core}>
      <Panel />
    </CoreProvider>,
  );
  return { windowViewGo, core };
}

const at = (place: Place, rest: Partial<WindowView> = {}): WindowView => ({
  ...view,
  ...rest,
  sidebar: { ...view.sidebar, ...rest.sidebar, place },
});

test("the Projects level lists what the Window shows, and its Hide and Show act on this Window", async () => {
  const windowViewHide = vi.fn(() => view);
  const windowViewShow = vi.fn(() => view);
  const { windowViewGo } = mount(view, { windowViewHide, windowViewShow });

  await screen.findByRole("button", { name: "Hide api" });
  expect(screen.getByRole("button", { name: "Hide app" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Hide web" })).toBeNull();
  expect(screen.queryByText("web")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Hide api" }));
  await waitFor(() =>
    expect(windowViewHide).toHaveBeenCalledWith({ kind: "project", path: "/code/api" }),
  );
  fireEvent.click(screen.getByRole("button", { name: /Hidden projects \(1\)/ }));
  expect(screen.getByText("web")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show" }));
  await waitFor(() =>
    expect(windowViewShow).toHaveBeenCalledWith({ kind: "project", path: "/code/web" }),
  );

  fireEvent.click(screen.getByRole("button", { name: /^app/ }));
  await waitFor(() =>
    expect(windowViewGo).toHaveBeenCalledWith({ kind: "project", path: "/code/app" }),
  );
});

test("a Group is a heading that folds through the view's open Groups; ungrouped Projects sit between", async () => {
  const grouped: Registry = {
    ...registered,
    groups: [{ id: 4, name: "Work" }],
    projects: registered.projects.map((project) =>
      project.path === "/code/app" ? { ...project, group: 4 } : project,
    ),
  };
  const windowViewOpenGroup = vi.fn(() => view);
  mount(view, { registryGet: () => grouped, windowViewOpenGroup });

  const heading = await screen.findByRole("button", { name: /Work/ });
  expect(heading.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByRole("button", { name: /^app/ })).toBeNull();
  expect(screen.getByRole("button", { name: /^api/ })).toBeTruthy();
  fireEvent.click(heading);
  await waitFor(() => expect(windowViewOpenGroup).toHaveBeenCalledWith(4, true));

  cleanup();
  mount(at({ kind: "projects" }, { sidebar: { ...view.sidebar, openGroups: [4] } }), {
    registryGet: () => grouped,
  });
  const open = await screen.findByRole("button", { name: /Work/ });
  expect(open.getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByRole("button", { name: /^app/ })).toBeTruthy();
});

test("the Worktrees level lists a Project's shown Worktrees, its hidden ones with Show, and goes into one", async () => {
  const windowViewShow = vi.fn(() => view);
  const windowViewGit = vi.fn(() => view);
  const { windowViewGo } = mount(at({ kind: "project", path: "/code/app" }), {
    windowViewShow,
    windowViewGit,
  });

  await screen.findByText("feat is hidden");
  fireEvent.click(screen.getByRole("button", { name: "Show" }));
  await waitFor(() =>
    expect(windowViewShow).toHaveBeenCalledWith({ kind: "worktree", path: "/code/app-feat" }),
  );

  fireEvent.click(screen.getByRole("button", { name: /^main/ }));
  await waitFor(() =>
    expect(windowViewGo).toHaveBeenCalledWith({ kind: "worktree", path: "/code/app" }),
  );
  expect(windowViewGit).toHaveBeenCalledWith(null, "/code/app");
  expect(await screen.findByRole("button", { name: "Pin" })).toBeTruthy();
});

test("Back and Forward retrace the places the panel went, and the breadcrumb goes up", async () => {
  const { windowViewGo } = mount(view, { folderList: () => ({ revision: 1, entries: [] }) });
  fireEvent.click(await screen.findByRole("button", { name: /^app/ }));
  fireEvent.click(await screen.findByRole("button", { name: /^main/ }));
  await screen.findByRole("button", { name: "Pin" });
  const crumbs = screen.getByRole("navigation", { name: "Where you are" });
  expect(crumbs.textContent).toBe("ProjectsAappmain");

  fireEvent.keyDown(document, { key: "[", code: "BracketLeft", metaKey: true });
  await screen.findByText("feat is hidden");
  expect(windowViewGo).toHaveBeenLastCalledWith({ kind: "project", path: "/code/app" });
  fireEvent.click(screen.getByRole("button", { name: /^Forward/ }));
  await screen.findByRole("button", { name: "Pin" });
  expect(windowViewGo).toHaveBeenLastCalledWith({ kind: "worktree", path: "/code/app" });
  expect(screen.getByRole<HTMLButtonElement>("button", { name: /^Forward/ }).disabled).toBe(true);

  fireEvent.click(screen.getByRole("button", { name: "Projects" }));
  await screen.findByRole("button", { name: "Hide api" });
});

test("drilling from the Projects into a Worktree opens a clicked file in the Preview tab, and Back returns to the Worktrees", async () => {
  const windowViewOpen = vi.fn(() => view);
  const { windowViewGo } = mount(view, {
    windowViewOpen,
    folderList: () => ({
      revision: 1,
      entries: [{ name: "README.md", kind: "file" as const, ignored: false }],
    }),
  });

  fireEvent.click(await screen.findByRole("button", { name: /^app/ }));
  fireEvent.click(await screen.findByRole("button", { name: /^main/ }));
  fireEvent.click(await screen.findByRole("button", { name: "README.md" }));
  await waitFor(() =>
    expect(windowViewOpen).toHaveBeenCalledWith({
      worktree: "/code/app",
      path: "README.md",
      line: null,
      split: "here",
      keep: false,
    }),
  );

  fireEvent.click(screen.getByRole("button", { name: /^Back/ }));
  await screen.findByText("feat is hidden");
  expect(windowViewGo).toHaveBeenLastCalledWith({ kind: "project", path: "/code/app" });
});

test("the Jump menu lists shown Pinned then Recent worktrees, and ⌥ digits go to them", async () => {
  const sidebar = {
    ...view.sidebar,
    pins: ["/code/api"],
    recents: ["/code/app-feat", "/code/app"],
  };
  const { windowViewGo } = mount(at({ kind: "projects" }, { sidebar }));
  await screen.findByRole("button", { name: "Hide api" });

  fireEvent.keyDown(document, { key: "E", code: "KeyE", metaKey: true, shiftKey: true });
  const menu = await screen.findByRole("menu", { name: "Jump" });
  const items = [...menu.querySelectorAll("[role='menuitemradio']")].map(
    (item) => item.textContent,
  );
  // app-feat is hidden in this Window, so it is neither listed nor numbered.
  expect(items).toEqual(["Aapi›dev⌥1", "Aapp›main⌥2"]);

  act(() => {
    fireEvent.keyDown(document, { key: "2", code: "Digit2", altKey: true });
  });
  await waitFor(() =>
    expect(windowViewGo).toHaveBeenCalledWith({ kind: "worktree", path: "/code/app" }),
  );
});

test("/ focuses the level's filter, which narrows its list until Escape clears it", async () => {
  mount(view);
  await screen.findByRole("button", { name: "Hide api" });
  fireEvent.keyDown(document.body, { key: "/", code: "Slash" });
  const field = screen.getByRole("textbox", { name: "Filter projects" });
  expect(document.activeElement).toBe(field);

  fireEvent.change(field, { target: { value: "AP" } });
  expect(screen.getByRole("button", { name: "Hide api" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Hide app" })).toBeTruthy();
  fireEvent.change(field, { target: { value: "pi" } });
  expect(screen.queryByRole("button", { name: "Hide app" })).toBeNull();
  fireEvent.keyDown(field, { key: "Escape" });
  expect((field as HTMLInputElement).value).toBe("");
  expect(screen.getByRole("button", { name: "Hide app" })).toBeTruthy();
});

test("arrow keys move focus row by row; Left climbs to the parent, then collapses it", async () => {
  const listed = at(
    { kind: "worktree", path: "/code/app" },
    { expanded: { "/code/app": { "/code/app": ["src"] } } },
  );
  const windowViewExpand = vi.fn(() => listed);
  const entries: Record<string, { name: string; kind: "folder" | "file" }[]> = {
    "": [
      { name: "src", kind: "folder" },
      { name: "a.json", kind: "file" },
      { name: "b.json", kind: "file" },
    ],
    src: [{ name: "main.ts", kind: "file" }],
  };
  mount(listed, {
    windowViewExpand,
    folderList: (_worktree, folder) => ({
      revision: 1,
      entries: entries[folder].map((e) => ({ ...e, ignored: false })),
    }),
  });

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
  const listed = at({ kind: "worktree", path: "/code/app" });
  mount(listed, {
    windowViewOpen: () => listed,
    folderList: () => ({
      revision: 1,
      entries: ["a.json", "b.json", "c.json"].map((name) => ({
        name,
        kind: "file" as const,
        ignored: false,
      })),
    }),
  });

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
