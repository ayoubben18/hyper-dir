import { type RefObject, useEffect } from "react";

/**
 * A text view with a caret: click to place it, arrow keys move it, Shift extends the
 * selection. WebKit draws a caret only in editable text, so the view is editable and every
 * edit is cancelled before it lands. Spread on the scrolling element, with `useReadOnly`.
 */
export const caretProps = {
  contentEditable: true,
  suppressContentEditableWarning: true,
  spellCheck: false,
  autoCorrect: "off",
  autoCapitalize: "off",
  "aria-readonly": true,
  "data-caret": "",
} as const;

/** Cancels every edit inside `ref`: typing, deleting, pasting, cutting, dropping, undo. */
export function useReadOnly(ref: RefObject<HTMLElement | null>, on = true) {
  useEffect(() => {
    const at = ref.current;
    if (!at || !on) return;
    const cancel = (event: Event) => event.preventDefault();
    // An IME's composition text cannot be cancelled in WebKit: take it back once it lands.
    const undo = () => document.execCommand("undo");
    at.addEventListener("beforeinput", cancel);
    at.addEventListener("input", undo);
    return () => {
      at.removeEventListener("beforeinput", cancel);
      at.removeEventListener("input", undo);
    };
  }, [ref, on]);
}
