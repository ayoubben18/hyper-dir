import type { Hunk } from "../../core";

/** Unchanged lines kept around each change. */
const CONTEXT = 3;
/** An unchanged run longer than this folds, past its context lines. */
const FOLD_OVER = 8;

/**
 * One line of a Diff, in unified order. `old` / `new` are its indices (from 0) in the old and
 * new texts; a removed line has no `new`, an added one no `old`. `change` is the index of the
 * hunk a removed or added line belongs to, and `pair` the line it is paired with for word marks
 * and side by side (the n-th removed line of a hunk with its n-th added line).
 */
export type DiffLine = {
  kind: "same" | "del" | "add";
  old: number | null;
  new: number | null;
  text: string;
  change: number | null;
  pair: number | null;
};

/** Unchanged lines `[from, to)` shown as one "N unchanged lines" row until unfolded. */
export type Fold = { from: number; to: number };

export type UnifiedRow = { kind: "line"; line: number } | { kind: "fold"; fold: Fold };

/** A side-by-side row: the old side's line and the new side's, either empty. */
export type SideRow =
  | { kind: "pair"; old: number | null; new: number | null }
  | { kind: "fold"; fold: Fold };

/**
 * Every line of the Diff: the unchanged lines of both texts with git's hunks woven in.
 * A hunk with a zero count starts after its start line, as git writes it.
 */
export function diffLines(hunks: Hunk[], oldLines: string[], newLines: string[]): DiffLine[] {
  const lines: DiffLine[] = [];
  let atOld = 0;
  let atNew = 0;
  const same = (until: number) => {
    for (; atOld < until; atOld++, atNew++) {
      lines.push({
        kind: "same",
        old: atOld,
        new: atNew,
        text: newLines[atNew] ?? "",
        change: null,
        pair: null,
      });
    }
  };
  hunks.forEach((hunk, change) => {
    const oldFrom = hunk.oldLines === 0 ? hunk.oldStart : hunk.oldStart - 1;
    const newFrom = hunk.newLines === 0 ? hunk.newStart : hunk.newStart - 1;
    same(oldFrom);
    const removedAt = lines.length;
    const addedAt = removedAt + hunk.oldLines;
    const paired = (j: number, other: number, count: number) => (j < count ? other + j : null);
    for (let j = 0; j < hunk.oldLines; j++) {
      const old = oldFrom + j;
      const pair = paired(j, addedAt, hunk.newLines);
      lines.push({ kind: "del", old, new: null, text: oldLines[old] ?? "", change, pair });
    }
    for (let j = 0; j < hunk.newLines; j++) {
      const at = newFrom + j;
      const pair = paired(j, removedAt, hunk.oldLines);
      lines.push({ kind: "add", old: null, new: at, text: newLines[at] ?? "", change, pair });
    }
    atOld = oldFrom + hunk.oldLines;
    atNew = newFrom + hunk.newLines;
  });
  same(oldLines.length);
  return lines;
}

/** The unchanged runs that fold, keeping `CONTEXT` lines next to each change. */
export function foldsOf(lines: DiffLine[]): Fold[] {
  const folds: Fold[] = [];
  let start = 0;
  for (let i = 0; i <= lines.length; i++) {
    if (i < lines.length && lines[i].kind === "same") continue;
    const length = i - start;
    const from = start === 0 ? 0 : start + CONTEXT;
    const to = i === lines.length ? i : i - CONTEXT;
    if (length > FOLD_OVER && to > from) folds.push({ from, to });
    start = i + 1;
  }
  return folds;
}

/** The fold hiding line `line`, if it is still folded. */
export function foldAt(folds: Fold[], unfolded: ReadonlySet<number>, line: number): Fold | null {
  return (
    folds.find((fold) => !unfolded.has(fold.from) && fold.from <= line && line < fold.to) ?? null
  );
}

/** One row per line, folded runs as one row each; `unfolded` holds the `from` of opened folds. */
export function unifiedRows(
  lines: DiffLine[],
  folds: Fold[],
  unfolded: ReadonlySet<number>,
): UnifiedRow[] {
  const rows: UnifiedRow[] = [];
  const closed = new Map(folds.filter((f) => !unfolded.has(f.from)).map((f) => [f.from, f]));
  for (let i = 0; i < lines.length; i++) {
    const fold = closed.get(i);
    if (fold) {
      rows.push({ kind: "fold", fold });
      i = fold.to - 1;
    } else rows.push({ kind: "line", line: i });
  }
  return rows;
}

/** Unchanged lines on both sides, each hunk's removed lines beside its added ones. */
export function sideRows(
  lines: DiffLine[],
  folds: Fold[],
  unfolded: ReadonlySet<number>,
): SideRow[] {
  const rows: SideRow[] = [];
  for (const row of unifiedRows(lines, folds, unfolded)) {
    if (row.kind === "fold") {
      rows.push(row);
      continue;
    }
    const line = lines[row.line];
    if (line.kind === "same") rows.push({ kind: "pair", old: row.line, new: row.line });
    else if (line.kind === "del") rows.push({ kind: "pair", old: row.line, new: line.pair });
    else if (line.pair === null) rows.push({ kind: "pair", old: null, new: row.line });
  }
  return rows;
}

/** The row showing line `line`: its own, or the fold hiding it. */
export function rowOf(rows: (UnifiedRow | SideRow)[], line: number): number {
  return rows.findIndex((row) =>
    row.kind === "fold"
      ? row.fold.from <= line && line < row.fold.to
      : "line" in row
        ? row.line === line
        : row.old === line || row.new === line,
  );
}

/** The first line of each change, in order: what ⌥↓ / ⌥↑ step through. */
export function changeStarts(lines: DiffLine[]): number[] {
  const starts: number[] = [];
  lines.forEach((line, i) => {
    if (line.change !== null && lines[i - 1]?.change !== line.change) starts.push(i);
  });
  return starts;
}
