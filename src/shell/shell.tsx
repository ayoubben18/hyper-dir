import { useEffect, useRef, useState } from "react";
import { useCommand, useCoreEvent, useResource, windowView } from "../core";
import type { Reveal } from "../files/files-panel";
import { Reader } from "../reader/reader";
import { Tabs } from "../reader/tabs";
import type { Mode } from "./modes";
import { GitPanel, Sidebar } from "./panels";
import { Rail } from "./rail";
import { WindowPopover } from "./window-popover";
import "./shell.css";
import "./projects.css";

/** One Window: titlebar strip, rail, sidebar, reading area and the Git panel. */
export function Shell() {
  const [mode, setMode] = useState<Mode | null>("files");
  const [adding, setAdding] = useState(false);
  const [popover, setPopover] = useState(false);
  const [reveal, setReveal] = useState<Reveal | null>(null);
  const view = useResource(windowView);
  const setGit = useCommand((c) => c.windowViewGit);
  const git = view.status === "ready" ? view.data.git : null;
  const shown = view.status === "ready" ? (view.data.splits[view.data.focused]?.tab ?? null) : null;
  const gitOpen = git?.open ?? false;
  const toggleGit = () => void setGit.run(!gitOpen, null);
  const latestToggle = useRef(toggleGit);
  latestToggle.current = toggleGit;
  const showAdding = (open: boolean) => {
    setAdding(open);
    if (open) setMode("projects");
  };

  useCoreEvent("menuRequested", ({ action }) => {
    if (action === "settings") setMode("settings");
    else if (action === "newWindow") setPopover(true);
  });
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || event.altKey || event.ctrlKey) return;
      if (event.shiftKey && event.code === "KeyG") latestToggle.current();
      else if (!event.shiftKey && event.code === "Comma") setMode("settings");
      else return;
      event.preventDefault();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="window">
      <header className="titlebar" data-tauri-drag-region>
        <div data-titlebar-slot data-tauri-drag-region>
          <Tabs />
        </div>
      </header>
      <main className="window-body">
        <Rail
          mode={mode}
          onMode={(m) => {
            setReveal(null);
            setMode((current) => (current === m ? null : m));
          }}
          gitOpen={gitOpen}
          onGit={toggleGit}
          popover={popover}
          onPopover={() => setPopover((open) => !open)}
          onProject={(path) => {
            setReveal({ path });
            setMode("files");
          }}
        />
        {mode && (
          <Sidebar
            mode={mode}
            onHide={() => setMode(null)}
            adding={adding}
            onAdding={showAdding}
            reveal={reveal}
          />
        )}
        <Reader />
        {popover && <WindowPopover onClose={() => setPopover(false)} />}
        {gitOpen && (
          <GitPanel
            onHide={() => void setGit.run(false, null)}
            worktree={git?.worktree ?? null}
            shown={shown}
          />
        )}
      </main>
    </div>
  );
}
