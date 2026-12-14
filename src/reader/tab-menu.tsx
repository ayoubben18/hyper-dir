import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import type { TabFile, WindowView } from "../core";
import { type Closing, tabsClosing } from "./labels";

const ITEMS: { closing: Closing; text: string; keys?: string }[] = [
  { closing: "this", text: "Close", keys: "⌘W" },
  { closing: "others", text: "Close Other Tabs", keys: "⌥⌘W" },
  { closing: "right", text: "Close Tabs to the Right" },
  { closing: "all", text: "Close All Tabs", keys: "⌥⇧⌘W" },
];

/** A Tab's right-click menu, at the pointer. */
export function TabMenu({
  view,
  file,
  at,
  onPick,
  onDismiss,
}: {
  view: WindowView;
  file: TabFile;
  at: { x: number; y: number };
  onPick: (files: TabFile[]) => void;
  onDismiss: () => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const latestDismiss = useRef(onDismiss);
  latestDismiss.current = onDismiss;

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") latestDismiss.current();
    };
    const onPress = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) latestDismiss.current();
    };
    const onBlur = () => latestDismiss.current();
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPress);
    window.addEventListener("blur", onBlur);
    root.current?.querySelector("button")?.focus();
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPress);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  // In the body, so no titlebar ancestor clips it; kept inside the Window's right edge.
  return createPortal(
    <div
      className="tab-menu"
      role="menu"
      ref={root}
      style={{ left: Math.min(at.x, window.innerWidth - 240), top: at.y }}
    >
      {ITEMS.map(({ closing, text, keys }) => {
        const files = tabsClosing(view, file, closing);
        return (
          <button
            key={closing}
            type="button"
            role="menuitem"
            disabled={files.length === 0}
            onClick={() => onPick(files)}
          >
            <span>{text}</span>
            {keys && <kbd>{keys}</kbd>}
          </button>
        );
      })}
    </div>,
    document.body,
  );
}
