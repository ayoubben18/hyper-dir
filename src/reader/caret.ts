import { type RefObject, useEffect } from "react";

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
 * Spread the returned props on the same element as `ref`; off, they are empty.
 */
export function useCaret(ref: RefObject<HTMLElement | null>, on = true) {
  useEffect(() => {
    const at = ref.current;
    if (!at || !on) return;
    const cancel = (event: Event) => event.preventDefault();
    // An IME's composition text cannot be cancelled in WebKit: take it back once it lands.
    // The undo's own `input` is skipped, so it never undoes twice.
    const undo = (event: Event) => {
      if ((event as InputEvent).inputType?.startsWith("history")) return;
      document.execCommand("undo");
    };
    at.addEventListener("beforeinput", cancel);
    at.addEventListener("input", undo);
    return () => {
      at.removeEventListener("beforeinput", cancel);
      at.removeEventListener("input", undo);
    };
  }, [ref, on]);
  return on ? caretProps : undefined;
}
