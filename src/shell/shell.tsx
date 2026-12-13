import { useEffect, useState } from "react";
import { useCoreEvent } from "../core";
import type { Mode } from "./modes";
import { GitPanel, Sidebar } from "./panels";
import { Rail } from "./rail";
import "./shell.css";

/** One Window: titlebar strip, rail, sidebar, reading area and the Git panel. */
export function Shell() {
  const [mode, setMode] = useState<Mode | null>("files");
  const [gitOpen, setGitOpen] = useState(false);
  const toggleGit = () => setGitOpen((open) => !open);

  useCoreEvent("settingsRequested", () => setMode("settings"));
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || event.altKey || event.ctrlKey) return;
      if (event.shiftKey && event.code === "KeyG") setGitOpen((open) => !open);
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
        <div data-titlebar-slot data-tauri-drag-region />
      </header>
      <main className="window-body">
        <Rail
          mode={mode}
          onMode={(m) => setMode((current) => (current === m ? null : m))}
          gitOpen={gitOpen}
          onGit={toggleGit}
        />
        {mode && <Sidebar mode={mode} onHide={() => setMode(null)} />}
        <div className="reader">
          <p className="hint">Files you open appear here.</p>
        </div>
        {gitOpen && <GitPanel onHide={() => setGitOpen(false)} />}
      </main>
    </div>
  );
}
