import { useEffect, useRef } from "react";
import { type Split, useCommand } from "../core";

/** How long scrolling rests before the top line is saved. */
const SAVE_TOP_AFTER_MS = 400;

/**
 * Keeps a Split's top line (from 1) in step with its view: `show(top)` runs when the stored
 * top line changes from elsewhere (an open at a line, a restore); call the returned function
 * on scroll, with how to read the first line in view, and it is saved once scrolling rests.
 */
export function useTopLine(split: Split, index: number, show: (top: number) => void) {
  const scrolled = useCommand((c) => c.windowViewScrolled);
  // The top line this view last scrolled to or saved; a different stored one is a jump.
  const known = useRef<number | null>(null);
  const saving = useRef<ReturnType<typeof setTimeout>>(undefined);
  const latestShow = useRef(show);
  latestShow.current = show;

  useEffect(() => {
    if (known.current === split.top) return;
    known.current = split.top;
    latestShow.current(split.top);
  }, [split.top]);
  useEffect(() => () => clearTimeout(saving.current), []);

  return (readTop: () => number) => {
    clearTimeout(saving.current);
    saving.current = setTimeout(() => {
      const top = readTop();
      if (top === known.current) return;
      known.current = top;
      void scrolled.run(index, top);
    }, SAVE_TOP_AFTER_MS);
  };
}
