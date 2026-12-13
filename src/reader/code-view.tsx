import { type CSSProperties, useMemo, useRef } from "react";
import type { Split } from "../core";
import type { Language } from "./highlight";
import { useTopLine } from "./top-line";
import { useHighlighting } from "./use-highlighting";
import { VirtualRows, type VirtualRowsHandle } from "./virtual-rows";

type CodeViewProps = { text: string; language: Language | null; split: Split; index: number };

/** Lines with numbers, coloured as the Highlighter catches up; scrolled to the Split's top line. */
export function CodeView({ text, language, split, index }: CodeViewProps) {
  const lines = useMemo(() => linesOf(text), [text]);
  const highlighting = useHighlighting(text, language);
  const list = useRef<VirtualRowsHandle>(null);
  const scrolled = useTopLine(split, index, (top) => list.current?.showAtTop(top - 1));

  return (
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
              {tokens?.length
                ? tokens.map((token, i) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: a line's tokens only change all together.
                    <span key={i} className={`syn-${token.role}`}>
                      {token.text}
                    </span>
                  ))
                : lines[row] || " "}
            </span>
          </div>
        );
      }}
    />
  );
}

/** The text's lines; a final newline ends the last line rather than starting another. */
export function linesOf(text: string): string[] {
  const all = text.split(/\r?\n/);
  return all.length > 1 && all.at(-1) === "" ? all.slice(0, -1) : all;
}
