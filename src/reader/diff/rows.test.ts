import { expect, test } from "vitest";
import type { Hunk } from "../../core";
import {
  changeStarts,
  type DiffLine,
  diffLines,
  foldsOf,
  type SideRow,
  sideRows,
  type UnifiedRow,
  unifiedRows,
} from "./rows";

const NONE_OPENED: ReadonlySet<number> = new Set();

const hunk = (oldStart: number, oldLines: number, newStart: number, newLines: number): Hunk => ({
  oldStart,
  oldLines,
  newStart,
  newLines,
});

const run = (name: string, count: number) =>
  Array.from({ length: count }, (_, i) => `${name}${i + 1}`);

function shownUnified(lines: DiffLine[], rows: UnifiedRow[]): string[] {
  return rows.map((row) =>
    row.kind === "fold"
      ? `fold ${row.fold.to - row.fold.from}`
      : `${lines[row.line].kind} ${lines[row.line].text}`,
  );
}

function shownSideBySide(lines: DiffLine[], rows: SideRow[]): string[] {
  const text = (at: number | null) => (at === null ? "·" : lines[at].text);
  return rows.map((row) =>
    row.kind === "fold"
      ? `fold ${row.fold.to - row.fold.from}`
      : `${text(row.old)} | ${text(row.new)}`,
  );
}

// a, b1..b9, c, d1..d8, e: a, c and e each rewritten, so b is a run of 9 and d a run of 8.
const oldText = ["a", ...run("b", 9), "c", ...run("d", 8), "e"];
const newText = ["A", ...run("b", 9), "C", ...run("d", 8), "E"];
const threeEdits = [hunk(1, 1, 1, 1), hunk(11, 1, 11, 1), hunk(20, 1, 20, 1)];

test("an unchanged run over 8 lines folds past 3 lines of context on each side, a run of 8 does not", () => {
  const lines = diffLines(threeEdits, oldText, newText);
  const folds = foldsOf(lines);

  expect(shownUnified(lines, unifiedRows(lines, folds, NONE_OPENED))).toEqual([
    "del a",
    "add A",
    "same b1",
    "same b2",
    "same b3",
    "fold 3",
    "same b7",
    "same b8",
    "same b9",
    "del c",
    "add C",
    ...run("d", 8).map((d) => `same ${d}`),
    "del e",
    "add E",
  ]);
});

test("unfolding a run shows its lines in place of the fold", () => {
  const lines = diffLines(threeEdits, oldText, newText);
  const folds = foldsOf(lines);
  const fold = unifiedRows(lines, folds, NONE_OPENED).find((row) => row.kind === "fold");
  if (fold?.kind !== "fold") throw new Error("expected a fold");

  const shown = shownUnified(lines, unifiedRows(lines, folds, new Set([fold.fold.from])));

  expect(shown).not.toContain("fold 3");
  expect(shown.slice(2, 11)).toEqual(run("b", 9).map((b) => `same ${b}`));
});

// r1 r2 → n1 n2 n3, z1 z2 → w, and "ins" inserted after q (a hunk with no removed lines).
const reshapedOld = ["x", "r1", "r2", "y", "z1", "z2", "q", "t"];
const reshapedNew = ["x", "n1", "n2", "n3", "y", "w", "q", "ins", "t"];
const reshaped = [hunk(2, 2, 2, 3), hunk(5, 2, 6, 1), hunk(7, 0, 8, 1)];

test("side by side pairs each change's removed lines with its added ones and pads the shorter side", () => {
  const lines = diffLines(reshaped, reshapedOld, reshapedNew);

  expect(shownSideBySide(lines, sideRows(lines, foldsOf(lines), NONE_OPENED))).toEqual([
    "x | x",
    "r1 | n1",
    "r2 | n2",
    "· | n3",
    "y | y",
    "z1 | w",
    "z2 | ·",
    "q | q",
    "· | ins",
    "t | t",
  ]);
});

test("change n of m counts each change once, however many lines it has", () => {
  const lines = diffLines(reshaped, reshapedOld, reshapedNew);

  expect(changeStarts(lines).map((at) => lines[at].text)).toEqual(["r1", "z1", "ins"]);
});
