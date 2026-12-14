import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import {
  type Registry,
  registry,
  type TabFile,
  useCommand,
  useResource,
  type WindowView,
  windowView,
} from "../core";
import { FileIcon } from "../file-icons";
import { Icon } from "../shell/icons";
import { drawnTabs, identityStyle, labelOf, sameFile, showHere, tabKey } from "./labels";
import { TabMenu } from "./tab-menu";

/** The Window view's drawn Tabs, in the titlebar. */
export function Tabs() {
  const view = useResource(windowView);
  const projects = useResource(registry);
  if (view.status !== "ready" || projects.status !== "ready") return null;
  return <TabStrip view={view.data} registry={projects.data} />;
}

function TabStrip({ view, registry }: { view: WindowView; registry: Registry }) {
  const open = useCommand((c) => c.windowViewOpen);
  const keep = useCommand((c) => c.windowViewKeep);
  const close = useCommand((c) => c.windowViewCloseTab);
  const closeTabs = useCommand((c) => c.windowViewCloseTabs);
  const [menu, setMenu] = useState<{ file: TabFile; x: number; y: number } | null>(null);
  const strip = useRef<HTMLDivElement>(null);
  const focusedFile = view.splits[view.focused]?.tab ?? null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: follows the focused Tab.
  useEffect(() => {
    strip.current
      ?.querySelector(".tab.focus")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [focusedFile?.worktree, focusedFile?.path]);
  const cut = useScrolledPast(strip, view.tabs.length);

  return (
    <>
      <div
        ref={strip}
        className={["tabs", cut.start && "cut-start", cut.end && "cut-end"]
          .filter(Boolean)
          .join(" ")}
        role="tablist"
        data-tauri-drag-region
        onScroll={cut.measure}
      >
        {drawnTabs(view).map((tab) => {
          const label = labelOf(registry, tab);
          const focus = sameFile(tab.file, focusedFile);
          const shown = view.splits.some((split) => sameFile(tab.file, split.tab));
          const full = `${label.project} › ${label.worktree} › ${tab.file.path}`;
          return (
            <div
              key={tabKey(tab.file)}
              className={focus ? "tab focus" : shown ? "tab vis" : "tab"}
              style={identityStyle(label)}
            >
              <button
                type="button"
                className="tab-main"
                role="tab"
                aria-selected={focus}
                title={tab.preview ? `${full} (preview)` : full}
                onClick={() => void open.run(showHere(tab.file))}
                onDoubleClick={() => void keep.run(tab.file)}
                onContextMenu={(event) => {
                  event.preventDefault();
                  setMenu({ file: tab.file, x: event.clientX, y: event.clientY });
                }}
                onAuxClick={(event) => {
                  // A middle click closes the Tab, as in a browser.
                  if (event.button === 1) void close.run(tab.file);
                }}
              >
                <span className="bar" />
                <span className="pn">
                  {label.project} › {label.worktree} ›
                </span>
                <FileIcon name={label.name} />
                <b className={tab.preview ? "tn preview" : "tn"}>{label.name}</b>
              </button>
              <button
                type="button"
                className="x"
                aria-label={`Close ${label.name}`}
                onClick={() => void close.run(tab.file)}
              >
                <Icon name="x" />
              </button>
            </div>
          );
        })}
      </div>
      {menu && (
        <TabMenu
          view={view}
          file={menu.file}
          at={menu}
          onPick={(files) => {
            setMenu(null);
            void closeTabs.run(files);
          }}
          onDismiss={() => setMenu(null)}
        />
      )}
    </>
  );
}

/** Which ends of a sideways scroller have content scrolled past them, as it scrolls, resizes or `content` changes. */
function useScrolledPast(scroller: RefObject<HTMLElement | null>, content: unknown) {
  const [cut, setCut] = useState({ start: false, end: false });
  const measure = useCallback(() => {
    const at = scroller.current;
    if (!at) return;
    const start = at.scrollLeft > 1;
    const end = at.scrollLeft + at.clientWidth < at.scrollWidth - 1;
    setCut((was) => (was.start === start && was.end === end ? was : { start, end }));
  }, [scroller]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: measures again as `content` changes.
  useEffect(() => {
    measure();
    const at = scroller.current;
    if (!at) return;
    const observer = new ResizeObserver(measure);
    observer.observe(at);
    return () => observer.disconnect();
  }, [measure, scroller, content]);
  return { ...cut, measure };
}
