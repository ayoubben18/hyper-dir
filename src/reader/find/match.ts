/** A match on one line: `line` from 0, `start`/`end` UTF-16 offsets into it, end exclusive. */
export type Match = { line: number; start: number; end: number };

/**
 * Every non-overlapping occurrence of `query` in `lines`, in reading order. Smart case:
 * case-insensitive unless the query has an uppercase letter. An empty query finds nothing.
 */
export function findInLines(lines: readonly string[], query: string): Match[] {
  if (query === "") return [];
  const ignoreCase = query === query.toLowerCase();
  // A RegExp folds case without changing lengths, which lowercasing both sides can do.
  const pattern = new RegExp(
    query.replace(/[\\^$.*+?()[\]{}|/]/g, "\\$&"),
    ignoreCase ? "giu" : "gu",
  );
  const matches: Match[] = [];
  lines.forEach((text, line) => {
    for (const found of text.matchAll(pattern)) {
      matches.push({ line, start: found.index, end: found.index + found[0].length });
    }
  });
  return matches;
}
