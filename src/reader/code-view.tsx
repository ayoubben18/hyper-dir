import { type CSSProperties, useEffect, useMemo, useReducer, useRef } from "react";
import { type Split, useCommand } from "../core";
import { type Highlighting, highlight, type Language } from "./highlight";
import { VirtualRows, type VirtualRowsHandle } from "./virtual-rows";

/** How long scrolling rests before the top line is saved. */
const SAVE_TOP_AFTER_MS = 400;

type CodeViewProps = { text: string; language: Language | null; split: Split; index: number };

/** Lines with numbers, coloured as the Highlighter catches up; scrolled to the Split's top line. */
export function CodeView({ text, language, split, index }: CodeViewProps) {
  const lines = useMemo(() => {
    const all = text.split(/\r?\n/);
    // A final newline ends the last line rather than starting another.
    return all.length > 1 && all.at(-1) === "" ? all.slice(0, -1) : all;
  }, [text]);
  const highlighting = useHighlighting(text, language);

  const list = useRef<VirtualRowsHandle>(null);
  const scrolled = useCommand((c) => c.windowViewScrolled);
  // The top line this view last scrolled to or saved; a different stored one is a jump.
  const known = useRef<number | null>(null);
  const saving = useRef<ReturnType<typeof setTimeout>>(undefined);

  useEffect(() => {
    if (known.current === split.top) return;
    known.current = split.top;
    list.current?.showAtTop(split.top - 1);
  }, [split.top]);
  useEffect(() => () => clearTimeout(saving.current), []);

  const onTop = (row: number) => {
    const top = row + 1;
    if (top === known.current) return;
    known.current = top;
    clearTimeout(saving.current);
    saving.current = setTimeout(() => void scrolled.run(index, top), SAVE_TOP_AFTER_MS);
  };

  return (
    <VirtualRows
      ref={list}
      className="code"
      count={lines.length}
      estimate={20}
      rowKey={(row) => row}
      onTop={onTop}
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

// Re-renders after each coloured chunk; a new text or language starts over.
function useHighlighting(text: string, language: Language | null) {
  const [, chunkArrived] = useReducer((n: number) => n + 1, 0);
  const current = useRef<Highlighting | null>(null);
  useEffect(() => {
    const highlighting = highlight(text, language);
    current.current = highlighting;
    const unsubscribe = highlighting.subscribe(chunkArrived);
    chunkArrived();
    return () => {
      unsubscribe();
      highlighting.dispose();
    };
  }, [text, language]);
  return current.current;
}
