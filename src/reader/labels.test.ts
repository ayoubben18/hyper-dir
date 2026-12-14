import { expect, test } from "vitest";
import type { WindowView } from "../core";
import { tabsClosing } from "./labels";

const file = (worktree: string, path: string) => ({ worktree, path });
const tab = (worktree: string, path: string) => ({
  project: worktree,
  file: file(worktree, path),
  preview: false,
});

// `/hidden`'s Tab is kept but not drawn, so no closing reaches it.
const view = {
  tabs: [tab("/w", "a"), tab("/hidden", "h"), tab("/w", "b"), tab("/w", "c")],
  shown: [{ project: "/w", worktrees: ["/w"] }],
} as unknown as WindowView;

const paths = (closing: Parameters<typeof tabsClosing>[2], at = "b") =>
  tabsClosing(view, file("/w", at), closing).map((f) => f.path);

test("closing is relative to the Tab and only reaches drawn Tabs", () => {
  expect(paths("this")).toEqual(["b"]);
  expect(paths("others")).toEqual(["a", "c"]);
  expect(paths("right")).toEqual(["c"]);
  expect(paths("right", "c")).toEqual([]);
  expect(paths("all")).toEqual(["a", "b", "c"]);
});
