import { expect, test } from "vitest";
import { dropTarget, type RailEntry, type Slot } from "./rail-drag";

const project = (path: string, group: number | null = null): RailEntry => ({
  kind: "project",
  path,
  group,
});
const folder = (id: number, open = false): RailEntry => ({ kind: "group", id, open });

/** Each entry 40px tall with a 4px gap, from y = 0. */
function lay(...entries: RailEntry[]): Slot[] {
  return entries.map((entry, i) => ({ entry, top: i * 44, bottom: i * 44 + 40 }));
}
// Heights inside slot `i`: its top edge, the middle (onto) and its bottom edge.
const top = (i: number) => i * 44 + 4;
const middle = (i: number) => i * 44 + 20;
const bottom = (i: number) => i * 44 + 36;

test("a Project dropped onto an ungrouped Project makes a Group with it", () => {
  const slots = lay(project("a"), project("b"), project("c"));
  expect(dropTarget(project("a"), slots, middle(2))).toEqual({
    drop: { kind: "makeGroup", project: "a", with: "c" },
    mark: { kind: "ring", key: "p:c" },
  });
});

test("a Project dropped onto a Group folder goes last in that Group", () => {
  const slots = lay(project("a"), folder(1), project("c"));
  expect(dropTarget(project("a"), slots, middle(1))).toEqual({
    drop: { kind: "moveProject", project: "a", to: { kind: "group", id: 1, before: null } },
    mark: { kind: "ring", key: "g:1" },
  });
});

test("a Project dropped between top-level entries moves there, with a line", () => {
  const slots = lay(project("a"), project("b"), project("c"));
  expect(dropTarget(project("a"), slots, bottom(1))).toEqual({
    drop: {
      kind: "moveProject",
      project: "a",
      to: { kind: "topLevel", before: { kind: "project", path: "c" } },
    },
    mark: { kind: "line", y: 86, inset: false },
  });
  expect(dropTarget(project("c"), slots, top(0))?.drop).toEqual({
    kind: "moveProject",
    project: "c",
    to: { kind: "topLevel", before: { kind: "project", path: "a" } },
  });
});

test("dropping where nothing changes is no drop", () => {
  const slots = lay(project("a"), project("b"), project("c"));
  expect(dropTarget(project("b"), slots, middle(1))).toBeNull();
  expect(dropTarget(project("b"), slots, bottom(0))).toBeNull();
  expect(dropTarget(project("b"), slots, top(2))).toBeNull();
  expect(dropTarget(project("c"), slots, 500)).toBeNull();
});

test("between an open Group's Projects is inside it; past its last Project is its end", () => {
  const slots = lay(project("a"), folder(1, true), project("b", 1), project("c", 1), project("d"));
  expect(dropTarget(project("a"), slots, top(3))?.drop).toEqual({
    kind: "moveProject",
    project: "a",
    to: { kind: "group", id: 1, before: "c" },
  });
  expect(dropTarget(project("a"), slots, bottom(3))).toEqual({
    drop: { kind: "moveProject", project: "a", to: { kind: "group", id: 1, before: null } },
    mark: { kind: "line", y: 174, inset: true },
  });
  expect(dropTarget(project("a"), slots, bottom(1))?.drop).toEqual({
    kind: "moveProject",
    project: "a",
    to: { kind: "group", id: 1, before: "b" },
  });
});

test("a grouped Project dropped at the top level leaves its Group", () => {
  const slots = lay(project("a"), folder(1, true), project("b", 1), project("c", 1), project("d"));
  expect(dropTarget(project("c", 1), slots, top(4))?.drop).toEqual({
    kind: "moveProject",
    project: "c",
    to: { kind: "topLevel", before: { kind: "project", path: "d" } },
  });
  expect(dropTarget(project("b", 1), slots, 500)?.drop).toEqual({
    kind: "moveProject",
    project: "b",
    to: { kind: "topLevel", before: null },
  });
  // Its own Group's folder is no target to drop onto: that half is before or after it.
  expect(dropTarget(project("b", 1), slots, top(1))?.drop).toEqual({
    kind: "moveProject",
    project: "b",
    to: { kind: "topLevel", before: { kind: "group", id: 1 } },
  });
  expect(dropTarget(project("c", 1), slots, bottom(2))).toBeNull();
});

test("a Group moves between top-level entries only, its open Projects counted as its own", () => {
  const slots = lay(project("a"), folder(1, true), project("b", 1), project("c"), folder(2));
  expect(dropTarget(folder(2), slots, top(0))).toEqual({
    drop: { kind: "moveGroup", id: 2, before: { kind: "project", path: "a" } },
    mark: { kind: "line", y: -1, inset: false },
  });
  expect(dropTarget(folder(1, true), slots, 500)?.drop).toEqual({
    kind: "moveGroup",
    id: 1,
    before: null,
  });
  expect(dropTarget(folder(2), slots, middle(2))?.drop).toEqual({
    kind: "moveGroup",
    id: 2,
    before: { kind: "project", path: "c" },
  });
  expect(dropTarget(folder(1, true), slots, top(3))).toBeNull();
  expect(dropTarget(folder(2), slots, 500)).toBeNull();
});
