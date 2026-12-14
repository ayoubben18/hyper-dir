import { useEffect, useRef } from "react";
import {
  type Registry,
  registry,
  useCommand,
  useResource,
  type WindowView,
  windowView,
} from "../core";
import { FileIcon } from "../file-icons";
import { Icon } from "../shell/icons";
import { drawnTabs, identityStyle, labelOf, sameFile, showHere, tabKey } from "./labels";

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
  const strip = useRef<HTMLDivElement>(null);
  const focusedFile = view.splits[view.focused]?.tab ?? null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: follows the focused Tab.
  useEffect(() => {
    strip.current
      ?.querySelector(".tab.focus")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [focusedFile?.worktree, focusedFile?.path]);

  return (
    <div ref={strip} className="tabs" role="tablist" data-tauri-drag-region>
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
  );
}
