import type { Element, ElementContent, Root, Text } from "hast";
import { defaultSchema } from "rehype-sanitize";
import { codeCandidates, linkCandidates } from "./links";

/**
 * GitHub's schema (keeps `details`/`summary`, `img`, `br`, tables; drops `script`, `iframe`
 * and any other unknown tag), plus `style` stripped with its text, which would otherwise
 * leak into the page, and without `source`, whose `srcset` would load past the `img` rule.
 */
export const SANITIZE_SCHEMA = {
  ...defaultSchema,
  tagNames: defaultSchema.tagNames?.filter((tag) => tag !== "source"),
  strip: [...(defaultSchema.strip ?? []), "style"],
};

/** Text that is code or already a link keeps its `@path`s as written. */
const LITERAL = new Set(["a", "code", "pre"]);

/**
 * An `@path` reference, as CLAUDE.md's `@AGENTS.md`: `@` after a space, a bracket or the
 * start, then a path; trailing sentence punctuation is not part of it.
 */
const AT_REFERENCE = /(^|[\s([{])@([\w~./-]*[\w~/-])/g;

const HEADINGS = new Set(["h1", "h2", "h3", "h4", "h5", "h6"]);
const BLOCKS = new Set([
  ...HEADINGS,
  "p",
  "pre",
  "blockquote",
  "ul",
  "ol",
  "li",
  "table",
  "tr",
  "hr",
  "details",
  "div",
  "dl",
  "dt",
  "dd",
]);

export type ReaderTreeOptions = {
  /** The Markdown file, relative to its Worktree. */
  file: string;
  /** The line an open landed on (from 1): the deepest block holding it is marked. */
  line: number | null;
  /** Filled with every path a link, a backticked path or an `@path` reference may name. */
  paths: Set<string>;
};

/**
 * A rehype plugin, run after sanitizing: gives headings GitHub-style ids (deduplicated with
 * `-1`, `-2`), gives blocks `data-line` / `data-end` (source lines, from 1), marks the block
 * holding `line`, wraps `@path` references in a `span` with `data-at-path`, and collects the
 * paths links and references may name.
 */
export function readerTree({ file, line, paths }: ReaderTreeOptions) {
  return (tree: Root) => {
    const slugs = new Map<string, number>();
    const holding: Element[] = [];
    const visit = (node: Element, parent: Element | Root) => {
      const { tagName, properties, position } = node;
      if (HEADINGS.has(tagName)) properties.id = deduplicated(slugOf(textOf(node)), slugs);
      if (BLOCKS.has(tagName) && position) {
        properties.dataLine = position.start.line;
        properties.dataEnd = position.end.line;
        if (line !== null && position.start.line <= line && line <= position.end.line) {
          holding.push(node);
        }
      }
      const found =
        tagName === "a" && typeof properties.href === "string"
          ? linkCandidates(properties.href, file)
          : tagName === "code" && !(parent.type === "element" && parent.tagName === "pre")
            ? codeCandidates(textOf(node), file)
            : null;
      for (const path of found?.paths ?? []) paths.add(path);
      if (!LITERAL.has(tagName) && properties.dataAtPath === undefined) {
        node.children = node.children.flatMap((child) =>
          child.type === "text" ? atReferences(child, file, paths) : [child],
        );
      }
      for (const child of node.children) if (child.type === "element") visit(child, node);
    };
    for (const child of tree.children) if (child.type === "element") visit(child, tree);
    // Visited parents first, so the last block holding the line is the deepest.
    const deepest = holding.at(-1);
    if (deepest)
      deepest.properties.className = [...classesOf(deepest.properties.className), "mark"];
  };
}

/** `text` split around its `@path` references, each a `span` whose candidates join `paths`. */
function atReferences(text: Text, file: string, paths: Set<string>): ElementContent[] {
  const out: ElementContent[] = [];
  let at = 0;
  for (const match of text.value.matchAll(AT_REFERENCE)) {
    const [, before, path] = match;
    const candidates = codeCandidates(path, file);
    if (!candidates) continue;
    const start = match.index + before.length;
    if (start > at) out.push({ type: "text", value: text.value.slice(at, start) });
    out.push({
      type: "element",
      tagName: "span",
      properties: { dataAtPath: path },
      children: [{ type: "text", value: `@${path}` }],
    });
    for (const candidate of candidates.paths) paths.add(candidate);
    at = start + 1 + path.length;
  }
  if (at === 0) return [text];
  if (at < text.value.length) out.push({ type: "text", value: text.value.slice(at) });
  return out;
}

export function textOf(node: Element | ElementContent): string {
  if (node.type === "text") return node.value;
  return node.type === "element" ? node.children.map(textOf).join("") : "";
}

function slugOf(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\s-]/gu, "")
    .replace(/\s/g, "-");
}

// As github-slugger: a repeat gets the next free `-n`, and that id counts as seen too.
function deduplicated(slug: string, seen: Map<string, number>): string {
  let id = slug;
  while (seen.has(id)) {
    const count = (seen.get(slug) ?? 0) + 1;
    seen.set(slug, count);
    id = `${slug}-${count}`;
  }
  seen.set(id, 0);
  return id;
}

function classesOf(value: unknown): string[] {
  if (Array.isArray(value)) return value.map(String);
  return typeof value === "string" ? value.split(" ") : [];
}
