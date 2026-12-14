import { type CSSProperties, type ReactNode, useMemo, useRef } from "react";
import { type LineMatch, type Split, useFoundInLines } from "../core";
import { type Find, FindBar, findKey, NO_QUERY, type SetFind, useCurrentMatch } from "./find";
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
  const query = find ?? NO_QUERY;
  const { matches, invalid } = useFoundInLines(lines, query);
  const onLine = useMemo(() => {
    const byLine = new Map<number, LineMatch[]>();
    for (const match of matches) {
      const onIt = byLine.get(match.line);
      if (onIt) onIt.push(match);
      else byLine.set(match.line, [match]);
    }
    return byLine;
  }, [matches]);
  // Opened at a line (a search result): start at the first match from there.
  const start = Math.max(
    matches.findIndex((match) => match.line >= (split.line ?? 1) - 1),
    0,
  );
  const found = useCurrentMatch(
    matches,
    findKey(query),
    (match) => list.current?.reveal(match.line),
    start,
  );

  return (
    <>
      {find && (
        <FindBar
          find={find}
          setFind={setFind}
          count={matches.length}
          invalid={invalid}
          index={found.index}
          step={found.step}
        />
      )}
      <VirtualRows
        ref={list}
        className="code"
        count={lines.length}
        estimate={20}
        rowKey={(row) => row}
        onTop={(row) => scrolled(() => row + 1)}
        row={(row) => {
          const tokens = highlighting?.line(row);
          return (
            <div
              className={split.line === row + 1 ? "l mark" : "l"}
              style={{ "--digits": String(lines.length).length } as CSSProperties}
            >
              <span className="n">{row + 1}</span>
              <span className="c">
                {tokens?.length || lines[row]
                  ? marked(
                      tokens?.length ? tokens : [{ text: lines[row], role: "plain" }],
                      onLine.get(row),
                      found.current,
                    )
                  : " "}
              </span>
            </div>
          );
        }}
      />
    </>
  );
}

/** A line's Tokens as spans, with Find's matches on it cut out as `<mark>`s. */
function marked(
  tokens: Token[],
  matches: LineMatch[] = [],
  current: LineMatch | null,
): ReactNode[] {
  const out: ReactNode[] = [];
  const add = (text: string, role: string, match?: LineMatch) => {
    const Tag = match ? "mark" : "span";
    const found = match === current ? "found current" : "found";
    out.push(
      <Tag key={out.length} className={match ? `syn-${role} ${found}` : `syn-${role}`}>
        {text}
      </Tag>,
    );
  };
  let at = 0;
  for (const { text, role } of tokens) {
    const end = at + text.length;
    let from = at;
    for (const match of matches) {
      if (match.end <= from || match.start >= end) continue;
      const start = Math.max(match.start, from);
      const stop = Math.min(match.end, end);
      if (start > from) add(text.slice(from - at, start - at), role);
      add(text.slice(start - at, stop - at), role, match);
      from = stop;
    }
    if (from < end) add(text.slice(from - at), role);
    at = end;
  }
  return out;
}

/** The text's lines; a final newline ends the last line rather than starting another. */
export function linesOf(text: string): string[] {
  const all = text.split(/\r?\n/);
  return all.length > 1 && all.at(-1) === "" ? all.slice(0, -1) : all;
}
