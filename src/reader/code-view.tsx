import { type CSSProperties, type ReactNode, useMemo, useRef } from "react";
import type { LineMatch, Span, Split } from "../core";
import { FIND_ROOM, type Find, type SetFind, useFindInLines } from "./find";
import type { Language, Token } from "./highlight";
import { useTopLine } from "./top-line";
import { useHighlighting } from "./use-highlighting";
import { VirtualRows, type VirtualRowsHandle } from "./virtual-rows";

type CodeViewProps = {
  text: string;
  language: Language | null;
  split: Split;
  index: number;
  find: Find | null;
  setFind: SetFind;
};

/**
 * Lines with numbers, coloured as the Highlighter catches up; scrolled to the Split's top line.
 * Find runs over every line, not only the rows on screen.
 */
export function CodeView({ text, language, split, index, find, setFind }: CodeViewProps) {
  const lines = useMemo(() => linesOf(text), [text]);
  const highlighting = useHighlighting(text, language);
  const list = useRef<VirtualRowsHandle>(null);
  const scrolled = useTopLine(split, index, (top) => list.current?.showAtTop(top - 1));
  // Opened at a line (a search result): start at the first match from there.
  const found = useFindInLines(
    find,
    setFind,
    lines,
    (line) => list.current?.reveal(line),
    (split.line ?? 1) - 1,
  );

  return (
    <>
      {found.bar}
      <VirtualRows
        ref={list}
        className="code"
        focusable
        inset={find ? FIND_ROOM : 0}
        count={lines.length}
        estimate={20}
        rowKey={(row) => row}
        onTop={(row) => scrolled(() => row + 1)}
        row={(row) => (
          <div
            className={split.line === row + 1 ? "l mark" : "l"}
            style={{ "--digits": String(lines.length).length } as CSSProperties}
          >
            <span className="n">{row + 1}</span>
            <span className="c">
              {marked(lines[row], highlighting?.line(row), found.onLine.get(row), found.current)}
            </span>
          </div>
        )}
      />
    </>
  );
}

/**
 * A line as spans: its Tokens (plain until coloured), with Find's matches on it cut out as
 * `<mark>`s and `words` (a Diff's changed words) as `.w` spans; a blank line keeps its height.
 */
export function marked(
  text: string,
  tokens: Token[] | null | undefined,
  matches: LineMatch[] = [],
  current: LineMatch | null,
  words: Span[] = [],
): ReactNode {
  if (!text) return " ";
  const cuts = new Set<number>();
  for (const { start, end } of [...matches, ...words]) cuts.add(start).add(end);
  const out: ReactNode[] = [];
  let at = 0;
  for (const { text: part, role } of tokens?.length ? tokens : [{ text, role: "plain" }]) {
    const end = at + part.length;
    const inside = [...cuts].filter((cut) => cut > at && cut < end).sort((a, b) => a - b);
    let from = at;
    for (const to of [...inside, end]) {
      const match = matches.find((m) => m.start <= from && to <= m.end);
      const word = words.some((w) => w.start <= from && to <= w.end);
      const classes = [
        `syn-${role}`,
        word && "w",
        match && "found",
        match === current && "current",
      ];
      const Tag = match ? "mark" : "span";
      out.push(
        <Tag key={out.length} className={classes.filter(Boolean).join(" ")}>
          {part.slice(from - at, to - at)}
        </Tag>,
      );
      from = to;
    }
    at = end;
  }
  return out;
}

/** The text's lines; a final newline ends the last line rather than starting another. */
export function linesOf(text: string): string[] {
  const all = text.split(/\r?\n/);
  return all.length > 1 && all.at(-1) === "" ? all.slice(0, -1) : all;
}
