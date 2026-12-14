import { useEffect, useRef } from "react";
import {
  type Registry,
  registry,
  useCommand,
  useResource,
  type WindowView,
  windowView,
} from "../core";
import { drawnTabs, sameFile, showHere, tabsClosing } from "./labels";
import { SplitPane } from "./split";
import "./reader.css";

/** The reading area: the Window view's Splits, and the reader's keys. */
export function Reader() {
  const view = useResource(windowView);
  const projects = useResource(registry);
  const failed = [view, projects].find((state) => state.status === "error");
  if (failed?.status === "error") {
    return (
      <div className="reader">
        <p className="hint">The reader is unavailable: {failed.error.message}</p>
      </div>
    );
  }
  if (view.status !== "ready" || projects.status !== "ready") return <div className="reader" />;
  return <Splits view={view.data} registry={projects.data} />;
}

function Splits({ view, registry }: { view: WindowView; registry: Registry }) {
  useReaderKeys(view);
  return (
    <div className="reader">
      {view.splits.map((split, index) => (
        <SplitPane
          // Splits have no identity of their own; their position is what the core names.
          // biome-ignore lint/suspicious/noArrayIndexKey: see above.
          key={index}
          view={view}
          registry={registry}
          split={split}
          index={index}
        />
      ))}
    </div>
  );
}

// ⌘W closes the focused Tab (⌥⌘W the others, ⌥⇧⌘W all), ⌘\ splits, ⌘1–⌘3 focus a Split, ⌃Tab / ⌃⇧Tab cycle Tabs.
// ⌘F is the focused Split's own (`split.tsx`), since Find's state is that Split's.
function useReaderKeys(view: WindowView) {
  const open = useCommand((c) => c.windowViewOpen);
  const closeTab = useCommand((c) => c.windowViewCloseTab);
  const closeTabs = useCommand((c) => c.windowViewCloseTabs);
  const split = useCommand((c) => c.windowViewSplit);
  const focus = useCommand((c) => c.windowViewFocus);
  const latest = useRef({ view, open, closeTab, closeTabs, split, focus });
  latest.current = { view, open, closeTab, closeTabs, split, focus };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const { view, open, closeTab, closeTabs, split, focus } = latest.current;
      const focused = view.splits[view.focused]?.tab ?? null;
      if (event.ctrlKey && !event.metaKey && !event.altKey && event.code === "Tab") {
        const tabs = drawnTabs(view);
        if (tabs.length === 0) return;
        const at = tabs.findIndex((tab) => sameFile(tab.file, focused));
        const step = event.shiftKey ? -1 : 1;
        const next = tabs[(at + step + tabs.length) % tabs.length];
        void open.run(showHere(next.file));
      } else if (event.metaKey && event.altKey && !event.ctrlKey && event.code === "KeyW") {
        if (event.shiftKey) {
          void closeTabs.run(drawnTabs(view).map((tab) => tab.file));
        } else if (focused) {
          void closeTabs.run(tabsClosing(view, focused, "others"));
        }
      } else if (event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) {
        const digit = /^Digit([1-3])$/.exec(event.code);
        if (event.code === "KeyW") {
          if (focused) void closeTab.run(focused);
        } else if (event.code === "Backslash") {
          void split.run();
        } else if (digit && Number(digit[1]) <= view.splits.length) {
          void focus.run(Number(digit[1]) - 1);
        } else return;
      } else return;
      event.preventDefault();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
}
