// The only importer of mermaid, loaded on the first diagram so other files never pay for it.
import type { Mermaid } from "mermaid";
import { type ReactNode, useEffect, useId, useState } from "react";
import type { Theme } from "../../core";
import { useShownTheme } from "../../theme";

let loading: Promise<Mermaid> | undefined;
/** Mermaid's config is global, so diagrams render one at a time, each under its own Theme. */
let queue: Promise<unknown> = Promise.resolve();

function load(): Promise<Mermaid> {
  loading ??= import("mermaid").then((module) => module.default);
  return loading;
}

type Drawn = { svg: string } | { error: string };

/**
 * A ```mermaid fence drawn as a diagram in the shown Theme's colours. `code` (the fence as
 * code) shows until it is drawn, and stays, with Mermaid's message, when it cannot be.
 */
export function MermaidDiagram({ text, code }: { text: string; code: ReactNode }) {
  const theme = useShownTheme();
  const id = `mermaid-${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const [drawn, setDrawn] = useState<Drawn | null>(null);

  useEffect(() => {
    if (!theme) return;
    let live = true;
    const show = (next: Drawn) => {
      if (live) setDrawn(next);
    };
    const run = queue.then(async () => {
      if (!live) return;
      const mermaid = await load();
      mermaid.initialize(config(theme));
      try {
        show({ svg: (await mermaid.render(id, text)).svg });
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
  }, [text, theme, id]);

  if (drawn && "svg" in drawn) {
    return (
      <div
        className="mermaid"
        // biome-ignore lint/security/noDangerouslySetInnerHtml: Mermaid's strict level returns SVG already sanitized by DOMPurify.
        dangerouslySetInnerHTML={{ __html: drawn.svg }}
      />
    );
  }
  return (
    <>
      {code}
      {drawn && <p className="mermaid-error">Diagram not drawn: {drawn.error}</p>}
    </>
  );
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
