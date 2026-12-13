import { useEffect, useReducer, useRef } from "react";
import { type Highlighting, highlight, type Language } from "./highlight";

/** Colours `text` in the Highlighter, re-rendering after each chunk; a new text or language starts over. */
export function useHighlighting(text: string, language: Language | null): Highlighting | null {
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
