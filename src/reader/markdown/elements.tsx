import type { Element } from "hast";
import {
  type ComponentProps,
  createContext,
  type MouseEvent,
  type ReactNode,
  useContext,
} from "react";
import type { Components, ExtraProps } from "react-markdown";
import { file as fileResource, type TabFile, useCommand, useResource } from "../../core";
import { languageOfFence } from "../highlight";
import { useHighlighting } from "../use-highlighting";
import {
  codeCandidates,
  hasScheme,
  isExternal,
  type LinkTarget,
  linkCandidates,
  resolved,
} from "./links";
import { MermaidDiagram } from "./mermaid";
import { textOf } from "./tree";

type MarkdownContextValue = {
  /** The Markdown file being read. */
  file: TabFile;
  /** Whether each collected path is a file; null until known. */
  exist: ReadonlyMap<string, boolean> | null;
  /** Scrolls the Split to the element with `id` (a heading's slug). */
  scrollTo(id: string): void;
};

type Props<Tag extends "a" | "code" | "pre" | "img" | "span"> = ComponentProps<Tag> & ExtraProps;

export const MarkdownContext = createContext<MarkdownContextValue | null>(null);

function useMarkdown(): MarkdownContextValue {
  const value = useContext(MarkdownContext);
  if (!value) throw new Error("Markdown elements render only inside MarkdownView");
  return value;
}

/** How the rendered Markdown's elements differ from plain HTML. */
export const ELEMENTS: Components = {
  a: Link,
  code: InlineCode,
  pre: CodeBlock,
  img: Image,
  span: Span,
  table: ({ node: _, ...props }) => (
    <div className="tbl">
      <table {...props} />
    </div>
  ),
};

function Link({ node: _, href, children, ...props }: Props<"a">) {
  const { file, exist, scrollTo } = useMarkdown();
  const external = useCommand((c) => c.externalOpen);
  if (!href) return <span {...props}>{children}</span>;
  if (href.startsWith("#")) {
    const go = (event: MouseEvent) => {
      event.preventDefault();
      scrollTo(href.slice(1));
    };
    return (
      <a {...props} href={href} onClick={go}>
        {children}
      </a>
    );
  }
  if (isExternal(href)) {
    const go = (event: MouseEvent) => {
      event.preventDefault();
      void external.run(href);
    };
    return (
      <a {...props} href={href} title={href} onClick={go}>
        {children}
      </a>
    );
  }
  const candidates = linkCandidates(href, file.path);
  const target = candidates && resolved(candidates, exist);
  if (target === null && candidates) {
    return (
      <span className="missing" title={`${href} is not a file in this Worktree`}>
        {children}
        <span className="nf">not found</span>
      </span>
    );
  }
  if (!target) return <span {...props}>{children}</span>;
  return <FileLink target={target}>{children}</FileLink>;
}

/** An `@path` reference (`readerTree` marks it) links its file when it exists; else plain text. */
function Span({ node, children, ...props }: Props<"span">) {
  const { file, exist } = useMarkdown();
  const path = node?.properties.dataAtPath;
  if (typeof path !== "string") return <span {...props}>{children}</span>;
  const candidates = codeCandidates(path, file.path);
  const target = candidates && resolved(candidates, exist);
  return target ? <FileLink target={target}>{children}</FileLink> : children;
}

function InlineCode({ node, children, ...props }: Props<"code">) {
  const { file, exist } = useMarkdown();
  const candidates = node && codeCandidates(textOf(node), file.path);
  const target = candidates && resolved(candidates, exist);
  const code = <code {...props}>{children}</code>;
  return target ? <FileLink target={target}>{code}</FileLink> : code;
}

function FileLink({ target, children }: { target: LinkTarget; children: ReactNode }) {
  const { file } = useMarkdown();
  const open = useCommand((c) => c.windowViewOpen);
  const go = (event: MouseEvent) => {
    event.preventDefault();
    void open.run({
      worktree: file.worktree,
      path: target.path,
      line: target.line,
      where: event.metaKey ? "here" : "beside",
      keep: true,
    });
  };
  return (
    <a
      className="flink"
      href={target.path}
      title={`Open ${target.path} beside (⌘-click: here)`}
      onClick={go}
    >
      {children}
    </a>
  );
}

/** A fenced block, coloured through the Highlighter; a `mermaid` fence is drawn as a diagram, math stays code. */
function CodeBlock({ node, children: _, ...props }: Props<"pre">) {
  const code = node?.children.find(
    (child): child is Element => child.type === "element" && child.tagName === "code",
  );
  const classes = code?.properties.className;
  const fence = Array.isArray(classes)
    ? String(classes.find((c) => String(c).startsWith("language-")) ?? "").slice(9)
    : "";
  const text = (code ? textOf(code) : "").replace(/\n$/, "");
  const highlighting = useHighlighting(text, fence ? languageOfFence(fence) : null);
  const block = (
    <pre {...props}>
      <code>
        {text.split("\n").map((line, row) => {
          const tokens = highlighting?.line(row);
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: a block's lines only change all together.
            <span key={row} className="pl">
              {tokens?.length
                ? tokens.map((token, i) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: as above.
                    <span key={i} className={`syn-${token.role}`}>
                      {token.text}
                    </span>
                  ))
                : line || " "}
            </span>
          );
        })}
      </code>
    </pre>
  );
  return fence === "mermaid" ? <MermaidDiagram text={text} code={block} /> : block;
}

/** Only the Worktree's own images load, as `data:` URLs; remote ones never do. */
function Image({ node: _, src, alt, ...props }: Props<"img">) {
  const { file } = useMarkdown();
  if (typeof src === "string" && hasScheme(src)) {
    return <span className="img-note">Remote image not loaded{alt ? `: ${alt}` : ""}</span>;
  }
  const path = typeof src === "string" ? linkCandidates(src, file.path)?.paths[0] : undefined;
  if (!path) return <span className="img-note">{alt}</span>;
  return <LocalImage worktree={file.worktree} path={path} alt={alt ?? ""} {...props} />;
}

function LocalImage({
  worktree,
  path,
  alt,
  ...props
}: { worktree: string; path: string; alt: string } & Omit<Props<"img">, "src" | "alt" | "node">) {
  const read = useResource(fileResource, { worktree, path });
  if (read.status === "loading") return null;
  const content = read.status === "ready" ? read.data.content : null;
  if (content?.kind === "image") {
    return <img {...props} src={`data:${content.mime};base64,${content.base64}`} alt={alt} />;
  }
  return (
    <span className="img-note missing">
      {alt || path}
      <span className="nf">{content?.kind === "missing" ? "not found" : "not an image"}</span>
    </span>
  );
}
