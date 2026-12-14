import { type ReactNode, useMemo, useRef } from "react";
import { type LineMatch, useFoundInLines } from "../../core";
import {
  type Find,
  findKey,
  NO_QUERY,
  type SetFind,
  useCurrentMatch,
  useFindBar,
} from "./find-bar";

/** Find over lines of text, whichever view draws them (a File's lines, a Diff's). */
export type FoundLines = {
  /** The matches on each line (from 0). */
  onLine: ReadonlyMap<number, LineMatch[]>;
  /** The match Find is on. */
  current: LineMatch | null;
  /** The find bar, while Find is open. */
  bar: ReactNode;
  /** The room the bar covers at the top of the view, to leave clear (0 while closed). */
  inset: number;
};

/**
 * Matches `find` over `lines` in the core and steps through them; `reveal(line)` brings the
 * current match's line into view. A new query starts at the first match on or after `from`.
 */
export function useFindInLines(
  find: Find | null,
  setFind: SetFind,
  lines: readonly string[],
  reveal: (line: number) => void,
  from = 0,
): FoundLines {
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
  const latestReveal = useRef(reveal);
  latestReveal.current = reveal;
  const start = Math.max(
    matches.findIndex((match) => match.line >= from),
    0,
  );
  const found = useCurrentMatch(
    matches,
    findKey(query),
    (match) => latestReveal.current(match.line),
    start,
  );
  const { bar, inset } = useFindBar(find, {
    setFind,
    count: matches.length,
    invalid,
    index: found.index,
    step: found.step,
  });
  return { onLine, current: found.current, bar, inset };
}
