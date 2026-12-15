// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import {
  type Candidate,
  CoreProvider,
  type FakeCore,
  fakeCore,
  type Registry,
  type WindowView,
} from "../core";
import { ProjectsPanel } from "./projects-panel";

afterEach(cleanup);

const saved: Registry = {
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
        { path: "/code/app", head: { kind: "branch", name: "main" }, locked: false, main: true },
        {
          path: "/code/app-hotfix",
          head: { kind: "detached", sha: "9f8e7d6c5b4a" },
          locked: true,
          main: false,
        },
      ],
    },
    {
      path: "/code/api",
      name: "api",
      colour: 2,
      missing: true,
      group: null,
      worktrees: [
        { path: "/code/api", head: { kind: "branch", name: "dev" }, locked: false, main: true },
      ],
    },
  ],
  revision: 3,
};

/** A Window view showing every Project and Worktree of `registry`. */
const showing = (registry: Registry): WindowView => ({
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
  visibility: { projects: { kind: "all", hidden: [] }, worktrees: { kind: "all", hidden: [] } },
  shown: registry.projects.map((p) => ({
    path: p.path,
    worktrees: p.worktrees.map((w) => w.path),
  })),
});

function renderPanel(
  core: FakeCore,
  {
    adding = false,
    reveal = null as string | null,
    renaming = null as number | null,
    onAdded = (_path: string) => {},
  } = {},
) {
  render(
    <CoreProvider core={core}>
      <ProjectsPanel
        adding={adding ? { request: null } : null}
        onAddProject={() => {}}
        onCloseAddCard={() => {}}
        onAdded={onAdded}
        reveal={reveal}
        renaming={renaming}
      />
    </CoreProvider>,
  );
}

function findWorktrees() {
  fireEvent.change(screen.getByRole("textbox", { name: "Folder path" }), {
    target: { value: "~/code/app-feat" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Find worktrees" }));
}

test("the panel lists each Project with its Worktrees and marks a missing folder", async () => {
  renderPanel(fakeCore({ registryGet: () => saved, windowViewGet: () => showing(saved) }));

  await screen.findByText("2 projects registered.", { exact: false });
  expect(screen.getByText("app")).toBeTruthy();
  expect(screen.getByText("main")).toBeTruthy();
  expect(screen.getByText("detached at 9f8e7d6")).toBeTruthy();
  expect(screen.getByText("Locked")).toBeTruthy();
  expect(screen.getByText("dev")).toBeTruthy();
  expect(screen.getAllByText("Folder missing")).toHaveLength(1);
});

test("the panel counts the Projects this Window hides and its Hide and Show act on this Window", async () => {
  const apiHidden: WindowView = {
    ...showing(saved),
    visibility: {
      projects: { kind: "all", hidden: ["/code/api"] },
      worktrees: { kind: "all", hidden: [] },
    },
    shown: [{ path: "/code/app", worktrees: ["/code/app", "/code/app-hotfix"] }],
  };
  const windowViewHide = vi.fn(() => apiHidden);
  const windowViewShow = vi.fn(() => apiHidden);
  renderPanel(
    fakeCore({
      registryGet: () => saved,
      windowViewGet: () => apiHidden,
      windowViewHide,
      windowViewShow,
    }),
  );

  await screen.findByText("2 projects registered, 1 hidden.", { exact: false });
  fireEvent.click(screen.getByRole("button", { name: "Hide worktree detached at 9f8e7d6" }));
  await waitFor(() =>
    expect(windowViewHide).toHaveBeenCalledWith({ kind: "worktree", path: "/code/app-hotfix" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Show" }));
  await waitFor(() =>
    expect(windowViewShow).toHaveBeenCalledWith({ kind: "project", path: "/code/api" }),
  );
});

test("removing a Project asks first and only the confirm removes it", async () => {
  const registryRemove = vi.fn(() => ({ ...saved, projects: saved.projects.slice(1) }));
  renderPanel(
    fakeCore({ registryGet: () => saved, windowViewGet: () => showing(saved), registryRemove }),
  );

  const [removeApp] = await screen.findAllByRole("button", { name: "Remove from list" });
  fireEvent.click(removeApp);
  expect(registryRemove).not.toHaveBeenCalled();

  const confirm = screen.getByRole("alert");
  expect(confirm.textContent).toContain("Remove app from the list?");
  fireEvent.click(within(confirm).getByRole("button", { name: "Remove from list" }));
  await waitFor(() => expect(registryRemove).toHaveBeenCalledWith("/code/app"));
});

test("the add card shows the Worktrees found and adds the Project it resolved to", async () => {
  const found: Candidate = {
    path: "/code/app",
    name: "app",
    worktrees: saved.projects[0].worktrees,
    resolvedFrom: { kind: "linkedWorktree", folder: "/code/app-feat" },
  };
  const registryInspect = vi.fn(() => found);
  const registryAdd = vi.fn(() => saved);
  const windowViewAdopt = vi.fn(() => showing(saved));
  const empty = { projects: [], groups: [], lastGroupId: 0, revision: 0 };
  const onAdded = vi.fn();
  renderPanel(
    fakeCore({
      registryGet: () => empty,
      windowViewGet: () => showing(empty),
      registryInspect,
      registryAdd,
      windowViewAdopt,
    }),
    { adding: true, onAdded },
  );

  await screen.findByText("0 projects registered.", { exact: false });
  findWorktrees();

  await screen.findByText("Found 2 worktrees");
  expect(registryInspect).toHaveBeenCalledWith("~/code/app-feat");
  expect(screen.getByText("app-feat is a worktree of app; adding app.")).toBeTruthy();
  expect(screen.getByText("detached at 9f8e7d6")).toBeTruthy();

  fireEvent.click(screen.getByRole("checkbox", { name: /detached at 9f8e7d6/ }));
  fireEvent.click(screen.getByRole("button", { name: "Add app" }));
  await waitFor(() => expect(registryAdd).toHaveBeenCalledWith("/code/app"));
  await waitFor(() =>
    expect(windowViewAdopt).toHaveBeenCalledWith("/code/app", ["/code/app-hotfix"]),
  );
  await waitFor(() => expect(onAdded).toHaveBeenCalledWith("/code/app"));
});

test("the revealed Project's card scrolls into view", async () => {
  const scrolled: Element[] = [];
  const spy = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(function (
    this: Element,
  ) {
    scrolled.push(this);
  });
  renderPanel(fakeCore({ registryGet: () => saved, windowViewGet: () => showing(saved) }), {
    reveal: "/code/api",
  });

  await waitFor(() => expect(scrolled).toHaveLength(1));
  expect(scrolled[0].querySelector(".pm-h b")?.textContent).toBe("api");
  spy.mockRestore();
});

test("the add card shows why a folder is refused", async () => {
  const core = fakeCore({
    registryGet: () => saved,
    windowViewGet: () => showing(saved),
  });
  renderPanel(core, { adding: true });
  await screen.findByText("2 projects registered.", { exact: false });

  core.fail("registryInspect", { kind: "alreadyRegistered", message: "app is already registered" });
  findWorktrees();
  expect((await screen.findByRole("alert")).textContent).toBe("app is already registered");

  core.fail("registryInspect", {
    kind: "notARepository",
    message: "/code/notes is not inside a git repository",
  });
  findWorktrees();
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toBe(
      "/code/notes is not inside a git repository",
    ),
  );
  expect(screen.queryByText(/^Found/)).toBeNull();
});

const project = (path: string, group: number | null) => ({
  path,
  name: path.slice(path.lastIndexOf("/") + 1),
  colour: 1,
  missing: false,
  group,
  worktrees: [{ path, head: { kind: "branch" as const, name: "main" }, locked: false, main: true }],
});

/** web, then the Group Talentino (hub, api), then docs. */
const grouped: Registry = {
  revision: 4,
  groups: [{ id: 7, name: "Talentino" }],
  lastGroupId: 7,
  projects: [
    project("/code/web", null),
    project("/code/hub", 7),
    project("/code/api", 7),
    project("/code/docs", null),
  ],
};

test("the panel lists Projects under their Groups in Registry order", async () => {
  renderPanel(fakeCore({ registryGet: () => grouped, windowViewGet: () => showing(grouped) }));

  const group = await screen.findByRole("region", { name: "Talentino" });
  expect(within(group).getByText("2 projects")).toBeTruthy();
  const names = [...document.querySelectorAll(".pm-h b")].map((b) => b.textContent);
  expect(names).toEqual(["web", "hub", "api", "docs"]);
  expect(within(group).queryByText("web")).toBeNull();
});

test("New group makes a Group of the Projects picked, under the name typed", async () => {
  const registryGroupCreate = vi.fn(() => grouped);
  renderPanel(
    fakeCore({
      registryGet: () => grouped,
      windowViewGet: () => showing(grouped),
      registryGroupCreate,
    }),
  );

  fireEvent.click(await screen.findByRole("button", { name: "New group" }));
  const form = screen.getByRole("form", { name: "New group" });
  const make = within(form).getByRole("button", { name: "Make group" }) as HTMLButtonElement;
  expect(make.disabled).toBe(true);
  fireEvent.change(within(form).getByRole("textbox", { name: "Group name" }), {
    target: { value: "Personal" },
  });
  fireEvent.click(within(form).getByRole("checkbox", { name: "docs" }));
  fireEvent.click(within(form).getByRole("checkbox", { name: "web" }));
  fireEvent.click(make);

  await waitFor(() =>
    expect(registryGroupCreate).toHaveBeenCalledWith("Personal", ["/code/web", "/code/docs"]),
  );
  await waitFor(() => expect(screen.queryByRole("form", { name: "New group" })).toBeNull());
});

test("a Group heading renames inline and deletes after saying its Projects stay", async () => {
  const registryGroupRename = vi.fn(() => grouped);
  const registryGroupDelete = vi.fn(() => grouped);
  renderPanel(
    fakeCore({
      registryGet: () => grouped,
      windowViewGet: () => showing(grouped),
      registryGroupRename,
      registryGroupDelete,
    }),
  );
  const group = await screen.findByRole("region", { name: "Talentino" });

  fireEvent.click(within(group).getByRole("button", { name: "Rename" }));
  const field = within(group).getByRole("textbox", { name: "Group name" });
  fireEvent.keyDown(field, { key: "Escape" });
  expect(within(group).queryByRole("textbox")).toBeNull();
  expect(registryGroupRename).not.toHaveBeenCalled();

  fireEvent.click(within(group).getByRole("button", { name: "Rename" }));
  const again = within(group).getByRole("textbox", { name: "Group name" });
  fireEvent.change(again, { target: { value: "Talentino work" } });
  fireEvent.keyDown(again, { key: "Enter" });
  await waitFor(() => expect(registryGroupRename).toHaveBeenCalledWith(7, "Talentino work"));

  fireEvent.click(within(group).getByRole("button", { name: "Delete group" }));
  const confirm = within(group).getByRole("alert");
  expect(confirm.textContent).toContain("Its projects stay, ungrouped.");
  fireEvent.click(within(confirm).getByRole("button", { name: "Delete group" }));
  await waitFor(() => expect(registryGroupDelete).toHaveBeenCalledWith(7));
});

test("the Group a rail drop just made opens with its name field", async () => {
  renderPanel(fakeCore({ registryGet: () => grouped, windowViewGet: () => showing(grouped) }), {
    renaming: 7,
  });
  const group = await screen.findByRole("region", { name: "Talentino" });
  expect(within(group).getByRole("textbox", { name: "Group name" })).toBe(document.activeElement);
});

test("the Group picker and Move up and Move down move a Project", async () => {
  const registryMoveProject = vi.fn(() => grouped);
  const registryMoveGroup = vi.fn(() => grouped);
  renderPanel(
    fakeCore({
      registryGet: () => grouped,
      windowViewGet: () => showing(grouped),
      registryMoveProject,
      registryMoveGroup,
    }),
  );

  fireEvent.change(await screen.findByRole("combobox", { name: "Group for web" }), {
    target: { value: "7" },
  });
  await waitFor(() =>
    expect(registryMoveProject).toHaveBeenCalledWith("/code/web", {
      kind: "group",
      id: 7,
      before: null,
    }),
  );
  fireEvent.change(screen.getByRole("combobox", { name: "Group for hub" }), {
    target: { value: "" },
  });
  await waitFor(() =>
    expect(registryMoveProject).toHaveBeenLastCalledWith("/code/hub", {
      kind: "topLevel",
      before: { kind: "project", path: "/code/docs" },
    }),
  );

  expect((screen.getByRole("button", { name: "Move web up" }) as HTMLButtonElement).disabled).toBe(
    true,
  );
  fireEvent.click(screen.getByRole("button", { name: "Move web down" }));
  await waitFor(() =>
    expect(registryMoveProject).toHaveBeenLastCalledWith("/code/web", {
      kind: "topLevel",
      before: { kind: "project", path: "/code/docs" },
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Move hub down" }));
  await waitFor(() =>
    expect(registryMoveProject).toHaveBeenLastCalledWith("/code/hub", {
      kind: "group",
      id: 7,
      before: null,
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Move Talentino up" }));
  await waitFor(() =>
    expect(registryMoveGroup).toHaveBeenCalledWith(7, { kind: "project", path: "/code/web" }),
  );
});
