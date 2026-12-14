import { type RefObject, useLayoutEffect, useRef } from "react";

/**
 * Keeps what `scroller` shows still when `inset`, the room its content leaves clear at the
 * top, changes: the content moves down by the change, so the scroll position follows it.
 */
export function useTopInset(scroller: RefObject<HTMLElement | null>, inset: number) {
  const last = useRef(inset);
  useLayoutEffect(() => {
    const at = scroller.current;
    if (at && inset !== last.current) at.scrollTop += inset - last.current;
    last.current = inset;
  }, [scroller, inset]);
}
