// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterAll, afterEach, beforeAll, expect, test, vi } from "vitest";
import {
  CoreProvider,
  fakeCore,
  type Registry,
  type SearchEntry,
  type SearchResults,
  type WindowView,
} from "../core";
import type { SearchPatch } from "../core/search";
import { snippetOf } from "./rows";
import { Spotlight } from "./spotlight";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

// happy-dom lays nothing out; the result list draws only the rows that fit its height.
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
      path: "/code/hub",
      name: "hub",
      colour: 2,
      missing: false,
      group: null,
      worktrees: [{ path: "/code/hub", head: branch("main"), locked: false, main: true }],
    },
  ],
};

const viewWith = (revision: number, query: string, namesOnly = false): WindowView => ({
  revision,
  expanded: {},
  sidebar: { place: { kind: "projects" }, pins: [], recents: [], openGroups: [] },
  tabs: [],
  splits: [
    { tab: null, top: 1, line: null, mode: "rendered", view: "file", against: "all", style: null },
  ],
  focused: 0,
  git: { open: false, worktree: null },
  search: {
    open: true,
    query,
    namesOnly,
    regex: false,
    matchCase: false,
    wholeWord: false,
    scope: { kind: "all" },
  },
  visibility: {
    projects: { kind: "all", hidden: [] },
    worktrees: { kind: "all", hidden: [] },
  },
  shown: [
    { path: "/code/app", worktrees: ["/code/app", "/code/app-feat"] },
    { path: "/code/hub", worktrees: ["/code/hub"] },
  ],
});

const idle: SearchResults = {
  revision: 1,
  run: 0,
  seq: 0,
  entries: new Map(),
  status: { kind: "idle" },
};

const done = (entries: SearchEntry[]) => () => ({
  ...idle,
  run: 1,
  entries,
  status: { kind: "done" as const, capped: [] },
});

const name = (project: string, path: string, score: number, positions: number[]): SearchEntry => ({
  kind: "name",
  key: `n\n${project}\n${path}`,
  project,
  path,
  worktrees: [project],
  positions,
  score,
});

/** "apiroutes" over two Projects: the core sends them in any order; scores rank them. */
const ranked = [
  name("/code/app", "src/app/api/routes.ts", 231, [8, 9, 10, 12, 13, 14, 15, 16, 17]),
  name("/code/hub", "src/apiRoutes.ts", 468, [4, 5, 6, 7, 8, 9, 10, 11, 12]),
  name("/code/app", "lib/apr.ts", 240, [4, 5, 6]),
];

function show(core: ReturnType<typeof fakeCore>, onClose = () => {}) {
  render(
    <CoreProvider core={core}>
      <Spotlight asked={0} onClose={onClose} />
    </CoreProvider>,
  );
}

test("typing searches after a pause, and a content hit shows its file, marked line and identical copies", async () => {
  const windowViewSetSearch = vi.fn(() => viewWith(2, "needle"));
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, ""),
    searchResults: () => ({ ...idle, entries: [] }),
    windowViewSetSearch,
  });
  show(core);
  const field = await screen.findByRole("searchbox", { name: "Search text" });
  expect(document.activeElement).toBe(field);

  vi.useFakeTimers();
  fireEvent.change(field, { target: { value: "need" } });
  act(() => vi.advanceTimersByTime(100));
  fireEvent.change(field, { target: { value: "needle" } });
  act(() => vi.advanceTimersByTime(149));
  expect(windowViewSetSearch).not.toHaveBeenCalled();
  act(() => vi.advanceTimersByTime(1));
  expect(windowViewSetSearch).toHaveBeenCalledWith({ query: "needle" });
  vi.useRealTimers();

  const found: SearchPatch = {
    revision: 3,
    run: 1,
    seq: 0,
    reset: true,
    ops: [
      {
        op: "upsert",
        entry: {
          kind: "content",
          key: "c\n/code/app\nsrc/lib.rs\n0",
          project: "/code/app",
          path: "src/lib.rs",
          worktrees: ["/code/app", "/code/app-feat"],
          hits: [{ line: 12, text: "let needle = 1;", ranges: [{ start: 4, end: 10 }] }],
        },
      },
      { op: "status", status: { kind: "done", capped: [] } },
    ],
  };
  act(() => core.emit("windowViewChanged", viewWith(2, "needle")));
  act(() => core.emit("searchPatch", found));

  expect(await screen.findByRole("button", { name: /lib\.rs/ })).toBeTruthy();
  const line = screen.getByText("12").closest("button");
  expect(line?.textContent).toBe("12let needle = 1;");
  expect(line?.querySelector("mark")?.textContent).toBe("needle");
  expect(line?.getAttribute("aria-current")).toBe("true");
  expect(screen.getByText("identical in")).toBeTruthy();
  expect(screen.getByRole("button", { name: "feat" })).toBeTruthy();
  expect(screen.getByText("1 result")).toBeTruthy();
});

test("names rank by score across Projects, each run of matched letters one mark", async () => {
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, "apiroutes", true),
    searchResults: done(ranked),
  });
  show(core);

  await screen.findByTitle("src/apiRoutes.ts");
  const names = [...document.querySelectorAll(".spot-name .nm")].map((n) => n.textContent);
  expect(names).toEqual(["apiRoutes.ts", "apr.ts", "routes.ts"]);
  const best = document.querySelector(".spot-name .r");
  expect([...(best?.querySelectorAll("mark") ?? [])].map((m) => m.textContent)).toEqual([
    "apiRoutes",
  ]);
  expect(best?.querySelector(".pchip")?.textContent).toBe("hub");
});

test.each([
  [[{ kind: "hits", limit: 20000 }], "Showing the first 20,000 matches: narrow the search"],
  [[{ kind: "names", limit: 500 }], "Showing the best 500 names: narrow the search"],
  [
    [
      { kind: "names", limit: 500 },
      { kind: "hits", limit: 20000 },
    ],
    "Showing the best 500 names and the first 20,000 matches: narrow the search",
  ],
] as const)("a capped run names the limit it hit: %j", async (capped, note) => {
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, "apiroutes", true),
    searchResults: () => ({
      ...done(ranked)(),
      status: { kind: "done" as const, capped: [...capped] },
    }),
  });
  show(core);

  expect(await screen.findByText(note)).toBeTruthy();
});

test("↑ and ↓ move the selection, Enter opens it at its line and closes, ⌘Enter opens it kept beside", async () => {
  const windowViewOpen = vi.fn(() => viewWith(2, "apiroutes", true));
  const onClose = vi.fn();
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, "apiroutes", true),
    searchResults: done(ranked),
    windowViewOpen,
  });
  show(core, onClose);
  const field = await screen.findByRole("searchbox", { name: "Search text" });
  await screen.findByTitle("src/apiRoutes.ts");
  const current = () => document.querySelector("[aria-current] .nm")?.textContent;

  expect(current()).toBe("apiRoutes.ts");
  fireEvent.keyDown(field, { key: "ArrowDown" });
  fireEvent.keyDown(field, { key: "ArrowDown" });
  fireEvent.keyDown(field, { key: "ArrowDown" });
  expect(current()).toBe("routes.ts");
  fireEvent.keyDown(field, { key: "ArrowUp" });
  expect(current()).toBe("apr.ts");

  fireEvent.keyDown(field, { key: "Enter" });
  expect(windowViewOpen).toHaveBeenCalledWith({
    worktree: "/code/app",
    path: "lib/apr.ts",
    line: null,
    where: "here",
    keep: false,
  });
  expect(onClose).toHaveBeenCalledTimes(1);

  fireEvent.keyDown(field, { key: "Enter", metaKey: true });
  expect(windowViewOpen).toHaveBeenLastCalledWith(
    expect.objectContaining({ path: "lib/apr.ts", where: "beside", keep: true }),
  );
});

/** A button focused before the Spotlight opens, and the Spotlight it opens. */
function Host({ core }: { core: ReturnType<typeof fakeCore> }) {
  const [open, setOpen] = useState(false);
  return (
    <CoreProvider core={core}>
      <button type="button" onClick={() => setOpen(true)}>
        Before
      </button>
      {open && <Spotlight asked={0} onClose={() => setOpen(false)} />}
    </CoreProvider>
  );
}

test("Esc and a press outside close it, and focus goes back where it was", async () => {
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, ""),
    searchResults: () => ({ ...idle, entries: [] }),
  });
  render(<Host core={core} />);
  const before = screen.getByRole("button", { name: "Before" });
  before.focus();
  fireEvent.click(before);

  const field = await screen.findByRole("searchbox", { name: "Search text" });
  expect(document.activeElement).toBe(field);
  expect(screen.getByText(/Type to search file names and contents in 2 projects/)).toBeTruthy();
  fireEvent.keyDown(field, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(before);

  fireEvent.click(before);
  const dialog = await screen.findByRole("dialog", { name: "Search" });
  fireEvent.pointerDown(dialog.parentElement as HTMLElement);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Esc closes it from anywhere: an option button, or nothing focused after a click", async () => {
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, ""),
    searchResults: () => ({ ...idle, entries: [] }),
  });
  render(<Host core={core} />);
  const before = screen.getByRole("button", { name: "Before" });

  fireEvent.click(before);
  const regex = await screen.findByRole("button", { name: "Regex" });
  regex.focus();
  fireEvent.keyDown(regex, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();

  // WebKit does not focus a clicked button, so focus falls to the body.
  fireEvent.click(before);
  fireEvent.click(await screen.findByRole("button", { name: "Regex" }));
  (document.activeElement as HTMLElement).blur();
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a bad pattern says so", async () => {
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, "("),
    searchResults: () => ({
      ...idle,
      run: 1,
      entries: [],
      status: { kind: "invalidQuery", message: "unclosed group" },
    }),
  });
  show(core);

  // Where the results would be, in place of "Searching…".
  expect(await screen.findByText("Invalid pattern: unclosed group")).toBeTruthy();
  expect(screen.queryByText("Searching…")).toBeNull();
  expect(screen.getByRole("searchbox", { name: "Search text" }).getAttribute("aria-invalid")).toBe(
    "true",
  );
});

test("a long line's snippet starts just before its match, so the match stays in view", () => {
  const text = `const value = ${"x".repeat(60)} + useSearch(query);`;
  const start = text.indexOf("useSearch");
  const snippet = snippetOf({ line: 3, text, ranges: [{ start, end: start + 9 }] });
  expect(snippet.text.startsWith("…")).toBe(true);
  const [range] = snippet.ranges;
  expect(snippet.text.slice(range.start, range.end)).toBe("useSearch");
  expect(range.start).toBeLessThanOrEqual(25);

  const short = { line: 1, text: "let needle;", ranges: [{ start: 4, end: 10 }] };
  expect(snippetOf(short)).toEqual({ text: short.text, ranges: short.ranges });
});
