import { type RefObject, useEffect, useState } from "react";
import { findInLines } from "./match";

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

/** The matches of `query` in the rendered text under `root`, found again whenever that DOM changes. */
export function useFoundRendered(root: RefObject<HTMLElement | null>, query: string): Range[] {
  const [ranges, setRanges] = useState<Range[]>([]);
  useEffect(() => {
    const at = root.current;
    if (!at) return;
    const find = () => setRanges(findRendered(at, query));
    find();
    if (query === "") return;
    const observer = new MutationObserver(find);
    observer.observe(at, { childList: true, subtree: true, characterData: true });
    return () => observer.disconnect();
  }, [root, query]);
  return ranges;
}

/** Every match of `query` in the rendered text under `root`, as DOM Ranges in reading order. */
function findRendered(root: HTMLElement, query: string): Range[] {
  if (query === "") return [];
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
  return findInLines(lines, query).map(({ line, start, end }) => {
    const range = document.createRange();
    range.setStart(...pointAt(pieces[line], start, false));
    range.setEnd(...pointAt(pieces[line], end, true));
    return range;
  });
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
export function paintFound(ranges: Range[], current: Range | null): () => void {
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
