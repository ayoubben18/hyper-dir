// The only importer of react-markdown, remark-gfm, rehype-raw and rehype-sanitize.
import { useEffect, useMemo, useRef } from "react";
import Markdown from "react-markdown";
import rehypeRaw from "rehype-raw";
import rehypeSanitize from "rehype-sanitize";
import remarkGfm from "remark-gfm";
import { filesExist, type Split, type TabFile, useResources } from "../../core";
import {
  type Find,
  FindBar,
  findKey,
  NO_QUERY,
  paintFound,
  type SetFind,
  useCurrentMatch,
  useFoundRendered,
} from "../find";
import { languageOf } from "../highlight";
import { useTopLine } from "../top-line";
import { ELEMENTS, MarkdownContext } from "./elements";
import { readerTree, SANITIZE_SCHEMA } from "./tree";
import "./markdown.css";

/** Shown rendered (or as source, by the Split's mode) rather than as code alone. */
export function isMarkdown(path: string): boolean {
  return languageOf(path) === "markdown";
}

type MarkdownViewProps = {
  text: string;
  file: TabFile;
  split: Split;
  index: number;
  find: Find | null;
  setFind: SetFind;
};

/**
 * `text` rendered: GFM, raw HTML sanitized, fenced code coloured, links to the Worktree's
 * files opening beside. The rendered text is the DOM under `article.md`; its blocks carry
 * `data-line` / `data-end` source lines, which the Split's top line and open-at-line use.
 * Find runs over that rendered text.
 */
export function MarkdownView({ text, file, split, index, find, setFind }: MarkdownViewProps) {
  const { tree, paths } = useMemo(() => {
    const paths = new Set<string>();
    // Called as a function (it is synchronous and has no hooks) so the plugin has collected
    // the link paths by the time they are asked about, and so the tree is built once per text.
    const tree = Markdown({
      children: text,
      remarkPlugins: [remarkGfm],
      rehypePlugins: [
        rehypeRaw,
        [rehypeSanitize, SANITIZE_SCHEMA],
        [readerTree, { file: file.path, line: split.line, paths }],
      ],
      components: ELEMENTS,
    });
    return { tree, paths: [...paths].sort() };
  }, [text, file.path, split.line]);

  const [found] = useResources(
    filesExist,
    paths.length > 0 ? [{ worktree: file.worktree, paths }] : [],
  );
  const exist = useMemo(() => {
    if (paths.length === 0) return new Map<string, boolean>();
    if (found?.status !== "ready") return null;
    return new Map(paths.map((path, i) => [path, found.data.exist[i] ?? false]));
  }, [paths, found]);

  const scroller = useRef<HTMLDivElement>(null);
  const scrolled = useTopLine(split, index, (top) => showLine(scroller.current, top));
  const context = useMemo(
    () => ({
      file,
      exist,
      scrollTo(id: string) {
        const at = scroller.current;
        const escaped = CSS.escape(decoded(id));
        const target = at?.querySelector(`[id="${escaped}"], [id="user-content-${escaped}"]`);
        if (at && target) at.scrollTop = offsetIn(at, target);
      },
    }),
    [file, exist],
  );

  const article = useRef<HTMLElement>(null);
  const query = find ?? NO_QUERY;
  const { ranges, invalid } = useFoundRendered(article, query);
  const onMatch = useCurrentMatch(ranges, findKey(query), (range) =>
    reveal(scroller.current, range),
  );
  useEffect(() => paintFound(ranges, onMatch.current), [ranges, onMatch.current]);

  return (
    <>
      {find && (
        <FindBar
          find={find}
          setFind={setFind}
          count={ranges.length}
          invalid={invalid}
          index={onMatch.index}
          step={onMatch.step}
        />
      )}
      <div
        ref={scroller}
        className="md-scroll"
        // biome-ignore lint/a11y/noNoninteractiveTabindex: focused by a click, so Home, End and the page keys scroll it
        tabIndex={0}
        onScroll={() => scrolled(() => topLineOf(scroller.current))}
      >
        <MarkdownContext value={context}>
          <article ref={article} className="md">
            {tree}
          </article>
        </MarkdownContext>
      </div>
    </>
  );
}

function blocksOf(scroller: HTMLElement): HTMLElement[] {
  return [...scroller.querySelectorAll<HTMLElement>("[data-line]")];
}

/** Scrolls the deepest block starting at or before `line` to the top. */
function showLine(scroller: HTMLElement | null, line: number) {
  if (!scroller) return;
  const block = blocksOf(scroller)
    .filter((b) => Number(b.dataset.line) <= line)
    .at(-1);
  scroller.scrollTop = block && line > 1 ? offsetIn(scroller, block) : 0;
}

/** The source line of the last block whose top is in view or above it. */
function topLineOf(scroller: HTMLElement | null): number {
  if (!scroller) return 1;
  const top = scroller.getBoundingClientRect().top + 1;
  let line = 1;
  for (const block of blocksOf(scroller)) {
    if (block.getBoundingClientRect().top > top) break;
    line = Number(block.dataset.line);
  }
  return line;
}

/** Scrolls `range` into the upper third of the view, unless it is in view already. */
function reveal(scroller: HTMLElement | null, range: Range) {
  if (!scroller) return;
  const at = range.getBoundingClientRect();
  const view = scroller.getBoundingClientRect();
  if (at.top >= view.top && at.bottom <= view.bottom) return;
  scroller.scrollTop += at.top - view.top - view.height / 3;
}

/** Where `element` sits in the scroller's content, less a little air above it. */
function offsetIn(scroller: HTMLElement, element: Element): number {
  const above = element.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
  return Math.max(scroller.scrollTop + above - 12, 0);
}

function decoded(id: string): string {
  try {
    return decodeURIComponent(id);
  } catch {
    return id;
  }
}
