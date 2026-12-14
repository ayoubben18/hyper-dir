import { type RefObject, useEffect, useState } from "react";

const caretProps = {
  contentEditable: true,
  suppressContentEditableWarning: true,
  spellCheck: false,
  autoCorrect: "off",
  autoCapitalize: "off",
  "aria-readonly": true,
  "data-caret": "",
} as const;

/**
 * Makes `ref` a text view with a caret: click to place it, arrow keys move it, Shift extends
 * the selection. WebKit draws a caret only in editable text, so the view is editable and every
 * edit is cancelled before it lands: typing, deleting, pasting, cutting, dropping, undo.
 * Spread `props` on the same element as `ref` (off, they are empty), and key the content
 * under it with `drawn`.
 */
export function useCaret(ref: RefObject<HTMLElement | null>, on = true) {
  // Bumped when an edit got through anyway, so React draws the content afresh.
  const [drawn, redraw] = useState(0);
  useEffect(() => {
    const at = ref.current;
    if (!at || !on) return;
    const cancel = (event: Event) => event.preventDefault();
    // An IME's composition cannot be cancelled in WebKit: leaving the view ends it, and any
    // text it left behind is thrown away with the DOM it changed. Undo is not used: the
    // page's one undo stack also holds the Find bar's typing.
    const leave = () => at.blur();
    const changed = () => {
      at.blur();
      redraw((n) => n + 1);
    };
    at.addEventListener("beforeinput", cancel);
    at.addEventListener("compositionstart", leave);
    at.addEventListener("input", changed);
    return () => {
      at.removeEventListener("beforeinput", cancel);
      at.removeEventListener("compositionstart", leave);
      at.removeEventListener("input", changed);
    };
  }, [ref, on]);
  return { props: on ? caretProps : undefined, drawn };
}
