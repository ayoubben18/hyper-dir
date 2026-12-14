// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, expect, test } from "vitest";
import {
  type Change,
  CoreProvider,
  type FileDiff,
  fakeCore,
  type OpenTarget,
  type Split,
  type WindowView,
} from "../../core";
import { DiffView } from ".";

afterEach(cleanup);

// happy-dom lays nothing out; the Diff's virtual list draws only the rows that fit its height.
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

const file = { worktree: "/code/app", path: "notes.txt" };

const split: Split = {
  tab: file,
  top: 1,
  line: null,
  mode: "rendered",
  view: "diff",
  against: "all",
  style: null,
};

const view: WindowView = {
  revision: 1,
  expanded: {},
  sidebar: { place: { kind: "projects" }, pins: [], recents: [], openGroups: [] },
  tabs: [],
  splits: [split],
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
  shown: [],
};

const text = (lines: string[]) => ({
  kind: "text" as const,
  text: lines.join("\n"),
  lossy: false,
  plain: false,
});

// two → TWO, four → FOUR, and "six" added at the end: three changes, +3 −2.
const edited: FileDiff = {
  revision: 1,
  kind: { kind: "changed" },
  old: text(["one", "two", "three", "four", "five"]),
  new: text(["one", "TWO", "three", "FOUR", "five", "six"]),
  hunks: [
    { oldStart: 2, oldLines: 1, newStart: 2, newLines: 1 },
    { oldStart: 4, oldLines: 1, newStart: 4, newLines: 1 },
    { oldStart: 5, oldLines: 0, newStart: 6, newLines: 1 },
  ],
  added: 3,
  removed: 2,
  mode: null,
};

const change: Change = {
  path: "notes.txt",
  from: null,
  letter: "M",
  lines: { added: 3, removed: 2 },
  staged: null,
  unstaged: { letter: "M", lines: { added: 3, removed: 2 } },
};

const stepChange = (code: "ArrowDown" | "ArrowUp") =>
  act(() => {
    fireEvent.keyDown(document, { code, altKey: true });
  });

test("a Split's Diff shows its lines and counts, steps through changes with ⌥↓ / ⌥↑, and opens the file at a new-side line", async () => {
  const focused: number[] = [];
  const opened: OpenTarget[] = [];
  const core = fakeCore({
    fileDiffGet: () => edited,
    windowViewFocus: (index) => {
      focused.push(index);
      return view;
    },
    windowViewOpen: (target) => {
      opened.push(target);
      return view;
    },
  });
  const { container } = render(
    <CoreProvider core={core}>
      <DiffView
        file={file}
        split={split}
        index={0}
        focused
        change={change}
        unfolded={{ opened: new Set(), open: () => {} }}
        find={null}
        setFind={() => {}}
      />
    </CoreProvider>,
  );

  await screen.findByText("3 changes");
  const linesOf = (kind: "add" | "del") =>
    [...container.querySelectorAll(`.l.${kind} .c`)].map((line) => line.textContent);
  expect(linesOf("del")).toEqual(["two", "four"]);
  expect(linesOf("add")).toEqual(["TWO", "FOUR", "six"]);
  expect(container.querySelector(".diff-sum .cnt")?.textContent).toBe("+3−2");

  stepChange("ArrowUp");
  expect(screen.getByText("change 3 of 3")).toBeTruthy();
  stepChange("ArrowDown");
  expect(screen.getByText("change 1 of 3")).toBeTruthy();
  stepChange("ArrowDown");
  expect(screen.getByText("change 2 of 3")).toBeTruthy();

  const lineFour = screen
    .getAllByTitle("Open the file at this line")
    .find((number) => number.textContent === "4");
  fireEvent.click(lineFour as HTMLElement);
  await waitFor(() =>
    expect(opened).toEqual([{ ...file, line: 4, where: "here", keep: false, view: "file" }]),
  );
  expect(focused).toEqual([0]);
});
