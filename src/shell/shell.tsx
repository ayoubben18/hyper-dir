import { useEffect, useState } from "react";
import { useCoreEvent } from "../core";
import type { Reveal } from "../files/files-panel";
import { Reader } from "../reader/reader";
import { Tabs } from "../reader/tabs";
import type { Mode } from "./modes";
import { GitPanel, Sidebar } from "./panels";
import { Rail } from "./rail";
import "./shell.css";
import "./projects.css";

/** One Window: titlebar strip, rail, sidebar, reading area and the Git panel. */
export function Shell() {
  const [mode, setMode] = useState<Mode | null>("files");
  const [gitOpen, setGitOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const [reveal, setReveal] = useState<Reveal | null>(null);
  const toggleGit = () => setGitOpen((open) => !open);
  const showAdding = (open: boolean) => {
    setAdding(open);
    if (open) setMode("projects");
  };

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
        {gitOpen && <GitPanel onHide={() => setGitOpen(false)} />}
      </main>
    </div>
  );
}
