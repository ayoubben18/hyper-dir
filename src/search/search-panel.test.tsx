// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, expect, test, vi } from "vitest";
import {
  CoreProvider,
  fakeCore,
  type Registry,
  type SearchResults,
  type WindowView,
} from "../core";
import type { SearchPatch } from "../core/search";
import { SearchPanel } from "./search-panel";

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
  projects: [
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

const viewWith = (revision: number, query: string): WindowView => ({
  revision,
  projects: {},
  tabs: [],
  splits: [
    { tab: null, top: 1, line: null, mode: "rendered", view: "file", against: "all", style: null },
  ],
  focused: 0,
  git: { open: false, worktree: null },
  search: {
    open: true,
    query,
    namesOnly: false,
    regex: false,
    matchCase: false,
    wholeWord: false,
    scope: { kind: "all" },
    collapsed: [],
  },
  visibility: {
    projects: { kind: "all", hidden: [] },
    worktrees: { kind: "all", hidden: [] },
  },
  shown: [{ path: "/code/app", worktrees: ["/code/app", "/code/app-feat"] }],
});

const nothing: SearchResults = {
  revision: 1,
  run: 0,
  seq: 0,
  entries: new Map(),
  status: { kind: "idle" },
};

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
    { op: "status", status: { kind: "done", capped: false } },
  ],
};

test("typing searches after a pause, and results show by Project with marked lines and identical copies", async () => {
  const windowViewSetSearch = vi.fn(() => viewWith(2, "needle"));
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, ""),
    searchResults: () => ({ ...nothing, entries: [] }),
    windowViewSetSearch,
  });
  render(
    <CoreProvider core={core}>
      <SearchPanel asked={0} />
    </CoreProvider>,
  );
  const field = await screen.findByRole("searchbox", { name: "Search text" });

  vi.useFakeTimers();
  fireEvent.change(field, { target: { value: "need" } });
  act(() => vi.advanceTimersByTime(100));
  fireEvent.change(field, { target: { value: "needle" } });
  act(() => vi.advanceTimersByTime(149));
  expect(windowViewSetSearch).not.toHaveBeenCalled();
  act(() => vi.advanceTimersByTime(1));
  expect(windowViewSetSearch).toHaveBeenCalledTimes(1);
  expect(windowViewSetSearch).toHaveBeenCalledWith({ query: "needle" });
  vi.useRealTimers();

  act(() => core.emit("windowViewChanged", viewWith(2, "needle")));
  act(() => core.emit("searchPatch", found));

  expect(await screen.findByRole("button", { name: /app/, expanded: true })).toBeTruthy();
  expect(screen.getByRole("button", { name: /lib\.rs/ })).toBeTruthy();
  const line = screen.getByText("12").closest("button");
  expect(line?.textContent).toBe("12let needle = 1;");
  expect(line?.querySelector("mark")?.textContent).toBe("needle");
  expect(screen.getByText("identical in")).toBeTruthy();
  expect(screen.getByRole("button", { name: "feat" })).toBeTruthy();
});

test("a bad pattern says so instead of results", async () => {
  const core = fakeCore({
    registryGet: () => registered,
    windowViewGet: () => viewWith(1, "("),
    searchResults: () => ({
      ...nothing,
      run: 1,
      entries: [],
      status: { kind: "invalidQuery", message: "unclosed group" },
    }),
  });
  render(
    <CoreProvider core={core}>
      <SearchPanel asked={0} />
    </CoreProvider>,
  );

  expect(await screen.findByText("Invalid pattern")).toBeTruthy();
  expect(screen.getByRole("searchbox", { name: "Search text" }).getAttribute("aria-invalid")).toBe(
    "true",
  );
});
