import { type ReactNode, type RefObject, useEffect, useMemo, useState } from "react";
import { type Query, useFoundInLines } from "../../core";
import {
  type Find,
  findKey,
  NO_QUERY,
  type SetFind,
  useCurrentMatch,
  useFindBar,
} from "./find-bar";

// Elements whose text reads as its own line: a match never runs from one into the next.
const BLOCKS = new Set([
  "P",
  "LI",
  "H1",
  "H2",
  "H3",
  "H4",
  "H5",
  "H6",
  "PRE",
  "BLOCKQUOTE",
  "TD",
  "TH",
  "DT",
  "DD",
  "SUMMARY",
  "DETAILS",
  "DIV",
  "ARTICLE",
  "FIGCAPTION",
]);

type Piece = { node: Text; at: number };

/** The rendered text as lines (one per block), with the text nodes each line is made of. */
type Rendered = { lines: string[]; pieces: Piece[][] };

/**
 * Find over the rendered text under `root` (one line per block element): matches are found
 * again whenever that DOM changes and painted without touching it; `reveal(range)` brings
 * the current match into view. Returns the find bar while Find is open, and the room it
 * covers at the top of the view (`useFindBar`).
 */
export function useFindRendered(
  find: Find | null,
  setFind: SetFind,
  root: RefObject<HTMLElement | null>,
  reveal: (match: Range) => void,
): { bar: ReactNode; inset: number } {
  const query = find ?? NO_QUERY;
  const { ranges, invalid } = useFoundRendered(root, query);
  const found = useCurrentMatch(ranges, findKey(query), reveal);
  useEffect(() => paintFound(ranges, found.current), [ranges, found.current]);
  return useFindBar(find, {
    setFind,
    count: ranges.length,
    invalid,
    index: found.index,
    step: found.step,
  });
}

/**
 * The matches of `query` in the rendered text under `root`, as DOM Ranges in reading order,
 * found again whenever that DOM changes; `invalid` when the Regex pattern does not compile.
 */
function useFoundRendered(
  root: RefObject<HTMLElement | null>,
  query: Query,
): { ranges: Range[]; invalid: string | null } {
  const [rendered, setRendered] = useState<Rendered | null>(null);
  const active = query.text !== "";
  useEffect(() => {
    const at = root.current;
    if (!at || !active) return setRendered(null);
    const read = () => setRendered(renderedLines(at));
    read();
    const observer = new MutationObserver(read);
    observer.observe(at, { childList: true, subtree: true, characterData: true });
    return () => observer.disconnect();
  }, [root, active]);
  const found = useFoundInLines(rendered?.lines ?? null, query);
  const ranges = useMemo(
    () =>
      rendered
        ? found.matches.map(({ line, start, end }) => {
            const range = document.createRange();
            range.setStart(...pointAt(rendered.pieces[line], start, false));
            range.setEnd(...pointAt(rendered.pieces[line], end, true));
            return range;
          })
        : [],
    [rendered, found.matches],
  );
  return { ranges, invalid: found.invalid };
}

function renderedLines(root: HTMLElement): Rendered {
  const lines: string[] = [];
  const pieces: Piece[][] = [];
  let block: Element | null = null;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node as Text;
    const owner = blockOf(text, root);
    if (owner !== block || lines.length === 0) {
      block = owner;
      lines.push("");
      pieces.push([]);
    }
    pieces[pieces.length - 1].push({ node: text, at: lines[lines.length - 1].length });
    lines[lines.length - 1] += text.data;
  }
  return { lines, pieces };
}

function blockOf(node: Node, root: HTMLElement): Element {
  let at = node.parentElement;
  while (at && at !== root && !BLOCKS.has(at.tagName)) at = at.parentElement;
  return at ?? root;
}

/** The text node and offset at `offset` in a line; an end prefers the node it closes. */
function pointAt(line: Piece[], offset: number, isEnd: boolean): [Text, number] {
  const piece = line.filter((p) => (isEnd ? p.at < offset : p.at <= offset)).at(-1) ?? line[0];
  return [piece.node, offset - piece.at];
}

const FOUND = "found";
const CURRENT = "found-current";

/**
 * Paints `ranges` as Find's matches, `current` as the one it is on, until the returned
 * function runs. Uses the CSS Custom Highlight API, which leaves the DOM untouched; without
 * it only the current match is shown, as the selection.
 */
function paintFound(ranges: Range[], current: Range | null): () => void {
  if (!("highlights" in CSS)) {
    if (current)
      getSelection()?.setBaseAndExtent(
        current.startContainer,
        current.startOffset,
        current.endContainer,
        current.endOffset,
      );
    return () => {};
  }
  const found = highlightNamed(FOUND);
  const on = highlightNamed(CURRENT);
  for (const range of ranges) if (range !== current) found.add(range);
  if (current) on.add(current);
  return () => {
    for (const range of ranges) found.delete(range);
    if (current) on.delete(current);
  };
}

// One Highlight per name, shared by every Split: each adds and removes its own ranges.
function highlightNamed(name: string): Highlight {
  let highlight = CSS.highlights.get(name);
  if (!highlight) {
    highlight = new Highlight();
    CSS.highlights.set(name, highlight);
  }
  return highlight;
}
