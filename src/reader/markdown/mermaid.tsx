// The only importer of mermaid, loaded on the first diagram so other files never pay for it.
import type { Mermaid } from "mermaid";
import { type MouseEvent, type ReactNode, useEffect, useId, useState } from "react";
import { type Theme, useCommand } from "../../core";
import { useShownTheme } from "../../theme";
import { isExternal } from "./links";

let loading: Promise<Mermaid> | undefined;
/** Mermaid removes any element holding the id it renders under, so each render takes a new one. */
let renders = 0;
/** Mermaid's config is global, so diagrams render one at a time, each under its own Theme. */
let queue: Promise<unknown> = Promise.resolve();

function load(): Promise<Mermaid> {
  loading ??= import("mermaid").then((module) => module.default);
  return loading;
}

type Drawn = { svg: string; width: number | null } | { error: string };

/** How far a diagram shrinks to fit the page; past that it scrolls sideways, so its text stays readable. */
const LEAST_SCALE = 0.7;

/**
 * A ```mermaid fence drawn as a diagram in the shown Theme's colours. `code` (the fence as
 * code) shows until it is drawn, and stays, with Mermaid's message, when it cannot be.
 */
export function MermaidDiagram({ text, code }: { text: string; code: ReactNode }) {
  const theme = useShownTheme();
  const block = useId().replace(/[^a-zA-Z0-9]/g, "");
  const [drawn, setDrawn] = useState<Drawn | null>(null);
  const external = useCommand((c) => c.externalOpen);

  useEffect(() => {
    if (!theme) return;
    let live = true;
    const show = (next: Drawn) => {
      if (live) setDrawn(next);
    };
    const run = queue.then(async () => {
      if (!live) return;
      const id = `mermaid-${block}-${++renders}`;
      const mermaid = await load();
      mermaid.initialize(config(theme));
      try {
        const { svg } = await mermaid.render(id, text);
        show({ svg, width: naturalWidth(svg) });
      } catch (error) {
        // A failed render can leave its scratch element behind.
        document.getElementById(`d${id}`)?.remove();
        show({ error: error instanceof Error ? error.message : String(error) });
      }
    });
    queue = run.catch(() => undefined);
    return () => {
      live = false;
    };
  }, [text, theme, block]);

  if (drawn && "svg" in drawn) {
    return (
      // biome-ignore lint/a11y/noStaticElementInteractions lint/a11y/useKeyWithClickEvents: only catches clicks on the diagram's own links.
      <div
        className="mermaid"
        onClick={(event) => followLink(event, (href) => void external.run(href))}
      >
        <div
          style={drawn.width ? { width: `max(100%, ${drawn.width * LEAST_SCALE}px)` } : undefined}
          // biome-ignore lint/security/noDangerouslySetInnerHtml: Mermaid's strict level returns SVG already sanitized by DOMPurify.
          dangerouslySetInnerHTML={{ __html: drawn.svg }}
        />
      </div>
    );
  }
  return (
    <>
      {code}
      {drawn && <p className="mermaid-error">Diagram not drawn: {drawn.error}</p>}
    </>
  );
}

/**
 * A diagram's link never navigates the app's window: a web or mail link opens outside, as
 * Markdown links do, and any other is dropped.
 */
function followLink(event: MouseEvent, open: (href: string) => void) {
  const link = (event.target as Element).closest("a");
  if (!link) return;
  event.preventDefault();
  const href = link.getAttribute("href") ?? link.getAttribute("xlink:href");
  if (href && isExternal(href)) open(href);
}

/** The width Mermaid laid the diagram out at, from the root `viewBox`. */
function naturalWidth(svg: string): number | null {
  const width = Number(/viewBox="[-\d.]+ [-\d.]+ ([\d.]+)/.exec(svg)?.[1]);
  return width > 0 ? width : null;
}

function config(theme: Theme) {
  const c = theme.colors;
  return {
    startOnLoad: false,
    securityLevel: "strict" as const,
    theme: "base" as const,
    darkMode: theme.kind === "dark",
    fontFamily: `"${theme.fonts.ui}", sans-serif`,
    themeVariables: {
      background: c.surface,
      fontFamily: `"${theme.fonts.ui}", sans-serif`,
      primaryColor: c.surface2,
      primaryTextColor: c.text,
      primaryBorderColor: c.borderStrong,
      secondaryColor: c.accentSoft,
      tertiaryColor: c.surface3,
      lineColor: c.text2,
      textColor: c.text,
      mainBkg: c.surface2,
      nodeBorder: c.borderStrong,
      clusterBkg: c.surface,
      clusterBorder: c.border,
      edgeLabelBackground: c.surface,
      noteBkgColor: c.accentSoft,
      noteTextColor: c.text,
      noteBorderColor: c.accent,
      actorBkg: c.surface2,
      actorBorder: c.borderStrong,
      actorTextColor: c.text,
      actorLineColor: c.text3,
      signalColor: c.text2,
      signalTextColor: c.text,
      labelBoxBkgColor: c.surface2,
      labelBoxBorderColor: c.border,
      labelTextColor: c.text,
      loopTextColor: c.text,
      activationBkgColor: c.surface3,
      activationBorderColor: c.borderStrong,
      sequenceNumberColor: c.onAccent,
    },
  };
}
