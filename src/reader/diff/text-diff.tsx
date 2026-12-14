import { type CSSProperties, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import {
  type DiffStyle,
  type FileDiff,
  type Span,
  type Split,
  type TabFile,
  useCommand,
} from "../../core";
import { plural } from "../../shell/plural";
import { linesOf, marked } from "../code-view";
import { type Find, type SetFind, useFindInLines } from "../find";
import type { Language } from "../highlight";
import { showHere } from "../labels";
import { Seg } from "../seg";
import { useHighlighting } from "../use-highlighting";
import { VirtualRows, type VirtualRowsHandle } from "../virtual-rows";
import {
  changeStarts,
  type DiffLine,
  diffLines,
  type Fold,
  foldAt,
  foldsOf,
  rowOf,
  type SideRow,
  sideRows,
  type UnifiedRow,
  unifiedRows,
} from "./rows";
import type { Unfolded } from "./unfolded";
import { type WordMarks, wordMarks } from "./words";

/** Rows of unchanged lines shown above a change that ⌥↓ / ⌥↑ lands on. */
const ABOVE_CHANGE = 3;

const MARKS: Record<DiffLine["kind"], string> = { same: "", del: "−", add: "+" };

type TextDiffProps = {
  diff: FileDiff;
  file: TabFile;
  split: Split;
  index: number;
  focused: boolean;
  unfolded: Unfolded;
  find: Find | null;
  setFind: SetFind;
  oldText: string;
  newText: string;
  language: Language | null;
  /** The chosen style; `sideBySide` is what shows, unified when the Split is too narrow. */
  style: DiffStyle;
  sideBySide: boolean;
  /** The Diff bar, with what this view adds at its end. */
  bar: (children: ReactNode) => ReactNode;
  /** Notes shown between the bar and the lines. */
  notes: ReactNode;
};

/**
 * A text file's Diff, unified or side by side: both texts coloured by the Highlighter, long
 * unchanged runs folded, changed words marked. ⌥↓ / ⌥↑ step through the changes; Find runs
 * over every line, folded ones included, and unfolds the run a match is in.
 */
export function TextDiff({
  diff,
  file,
  split,
  index,
  focused,
  unfolded,
  find,
  setFind,
  oldText,
  newText,
  language,
  style,
  sideBySide,
  bar,
  notes,
}: TextDiffProps) {
  const oldLines = useMemo(() => textLines(oldText), [oldText]);
  const newLines = useMemo(() => textLines(newText), [newText]);
  const lines = useMemo(
    () => diffLines(diff.hunks, oldLines, newLines),
    [diff.hunks, oldLines, newLines],
  );
  const folds = useMemo(() => foldsOf(lines), [lines]);
  const rows: (UnifiedRow | SideRow)[] = useMemo(
    () =>
      sideBySide
        ? sideRows(lines, folds, unfolded.opened)
        : unifiedRows(lines, folds, unfolded.opened),
    [sideBySide, lines, folds, unfolded.opened],
  );
  const texts = useMemo(() => lines.map((line) => line.text), [lines]);
  const words = useWords(lines);
  const oldColours = useHighlighting(oldText, language);
  const newColours = useHighlighting(newText, language);
  const list = useRef<VirtualRowsHandle>(null);

  // Brings a line on screen once its fold, if any, has opened.
  const [target, setTarget] = useState<{ line: number; top: boolean } | null>(null);
  const goTo = (line: number, top: boolean) => {
    const fold = foldAt(folds, unfolded.opened, line);
    if (fold) unfolded.open(fold.from);
    setTarget({ line, top });
  };
  useEffect(() => {
    if (!target) return;
    const row = rowOf(rows, target.line);
    if (target.top) list.current?.showAtTop(Math.max(row - ABOVE_CHANGE, 0));
    else list.current?.reveal(row);
    setTarget(null);
  }, [target, rows]);

  const starts = useMemo(() => changeStarts(lines), [lines]);
  const [on, setOn] = useState<number | null>(null);
  const change = on === null ? null : Math.min(on, starts.length - 1);
  useChangeKeys(focused && starts.length > 0, (by) => {
    const next =
      change === null
        ? by === 1
          ? 0
          : starts.length - 1
        : (change + by + starts.length) % starts.length;
    setOn(next);
    goTo(starts[next], true);
  });

  const found = useFindInLines(find, setFind, texts, (line) => goTo(line, false));
  const focus = useCommand((c) => c.windowViewFocus);
  const open = useCommand((c) => c.windowViewOpen);
  const openAt = async (line: number) => {
    // The open lands in the focused Split, so this one takes focus first.
    await focus.run(index);
    void open.run({ ...showHere(file), line, view: "file" });
  };

  const content = (at: number, side: "old" | "new", withMatches: boolean) => {
    const line = lines[at];
    const colours = side === "old" ? oldColours : newColours;
    const number = side === "old" ? line.old : line.new;
    return (
      <span className="c">
        {marked(
          line.text,
          number === null ? null : colours?.line(number),
          withMatches ? found.onLine.get(at) : undefined,
          found.current,
          words(at),
        )}
      </span>
    );
  };
  const newNumber = (line: number | null) =>
    line === null ? (
      <span className="n" />
    ) : (
      <button
        type="button"
        className="n"
        title="Open the file at this line"
        onClick={() => void openAt(line + 1)}
      >
        {line + 1}
      </button>
    );
  const unifiedRow = (at: number) => {
    const line = lines[at];
    return (
      <div className={`l ${line.kind}`}>
        <span className="n">{line.old === null ? "" : line.old + 1}</span>
        {newNumber(line.new)}
        <span className="m">{MARKS[line.kind]}</span>
        {content(at, line.kind === "del" ? "old" : "new", true)}
      </div>
    );
  };
  const cell = (at: number | null, side: "old" | "new") => {
    if (at === null) return <div className="sc emp" />;
    const line = lines[at];
    return (
      <div className={`sc ${line.kind}`}>
        {side === "old" ? <span className="n">{(line.old ?? 0) + 1}</span> : newNumber(line.new)}
        {content(at, side, (line.kind === "del") === (side === "old"))}
      </div>
    );
  };

  return (
    <>
      {bar(
        <>
          {starts.length > 0 && (
            <span className="at">
              {change === null
                ? plural(starts.length, "change")
                : `change ${change + 1} of ${starts.length}`}
            </span>
          )}
          <StyleSwitch split={split} index={index} style={style} />
        </>,
      )}
      {notes}
      <div className="diff-rows">
        {found.bar}
        <VirtualRows
          ref={list}
          className="code diff"
          count={rows.length}
          estimate={20}
          rowKey={(at) => keyOf(rows[at])}
          row={(at) => {
            const row = rows[at];
            const digits = String(Math.max(oldLines.length, newLines.length)).length;
            return (
              <div style={{ "--digits": digits } as CSSProperties}>
                {row.kind === "fold" ? (
                  <FoldRow fold={row.fold} unfolded={unfolded} />
                ) : "line" in row ? (
                  unifiedRow(row.line)
                ) : (
                  <div className="sbs">
                    {cell(row.old, "old")}
                    {cell(row.new, "new")}
                  </div>
                )}
              </div>
            );
          }}
        />
      </div>
    </>
  );
}

const STYLES: [DiffStyle, string][] = [
  ["unified", "Unified"],
  ["sideBySide", "Side by side"],
];

/** Unified / Side by side, overriding the Setting in this Split. */
function StyleSwitch({ split, index, style }: { split: Split; index: number; style: DiffStyle }) {
  const setView = useCommand((c) => c.windowViewSplitView);
  return (
    <Seg
      label="Diff style"
      name={`style-${index}`}
      value={style}
      options={STYLES}
      onChange={(next) => void setView.run(index, split.view, split.against, next)}
    />
  );
}

function FoldRow({ fold, unfolded }: { fold: Fold; unfolded: Unfolded }) {
  return (
    <button type="button" className="fold" onClick={() => unfolded.open(fold.from)}>
      {plural(fold.to - fold.from, "unchanged line")}
    </button>
  );
}

/** The changed words on a line paired with another, computed once per pair as rows render. */
function useWords(lines: DiffLine[]): (at: number) => Span[] | undefined {
  return useMemo(() => {
    const byRemoved = new Map<number, WordMarks | null>();
    return (at) => {
      const line = lines[at];
      if (line.pair === null) return undefined;
      const [removed, added] = line.kind === "del" ? [at, line.pair] : [line.pair, at];
      let marks = byRemoved.get(removed);
      if (marks === undefined) {
        marks = wordMarks(lines[removed].text, lines[added].text);
        byRemoved.set(removed, marks);
      }
      return line.kind === "del" ? marks?.old : marks?.new;
    };
  }, [lines]);
}

/** ⌥↓ / ⌥↑ step to the next / previous change while `active`: the focused Split's Diff. */
function useChangeKeys(active: boolean, step: (by: 1 | -1) => void) {
  const latestStep = useRef(step);
  latestStep.current = step;
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (!event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return;
      if (event.code !== "ArrowDown" && event.code !== "ArrowUp") return;
      if (event.target instanceof HTMLInputElement) return;
      event.preventDefault();
      latestStep.current(event.code === "ArrowDown" ? 1 : -1);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [active]);
}

/** A missing side has no lines (`linesOf` reads "" as one empty line). */
function textLines(text: string): string[] {
  return text === "" ? [] : linesOf(text);
}

function keyOf(row: UnifiedRow | SideRow): string {
  if (row.kind === "fold") return `f${row.fold.from}`;
  return "line" in row ? `l${row.line}` : `p${row.old}:${row.new}`;
}
