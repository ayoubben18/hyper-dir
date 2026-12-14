import { useEffect, useRef, useState } from "react";
import {
  type SearchChanges,
  useCommand,
  useCoreEvent,
  useResource,
  type WindowView,
  windowView,
} from "../core";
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
  const [searchAsked, setSearchAsked] = useState(0);
  // The Project last picked in the rail: ⌘⌥F's fallback when no Split shows a file.
  const [lastProject, setLastProject] = useState<string | null>(null);
  const view = useResource(windowView);
  const setSearch = useCommand((c) => c.windowViewSetSearch);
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

  useSearchOpen(view.status === "ready" ? view.data : null, mode, setMode);
  useLanding(view.status === "ready" ? view.data : null, (landed) => {
    setReveal(landed);
    setMode("files");
  });
  const askSearch = (changes: SearchChanges) => {
    setMode("search");
    setSearchAsked((asked) => asked + 1);
    void setSearch.run(changes);
  };

  // ⌘⇧F, ⌘⌥F and ⌘P reach the UI only as menu items, so a key never acts twice.
  useCoreEvent("menuRequested", ({ action }) => {
    if (action === "settings") setMode("settings");
    else if (action === "newWindow") setPopover(true);
    else if (action === "searchAll") askSearch({ scope: { kind: "all" }, namesOnly: false });
    else if (action === "goToFile") askSearch({ namesOnly: true });
    else if (action === "searchProject" && view.status === "ready") {
      const current = currentProject(view.data) ?? lastProject;
      const { scope } = view.data.search;
      const on = scope.kind === "project" && scope.path === current;
      askSearch(
        current && !on ? { scope: { kind: "project", path: current } } : { scope: { kind: "all" } },
      );
    }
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
            setLastProject(path);
            setReveal({ kind: "project", path });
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
            searchAsked={searchAsked}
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

/** The Project of the file the focused Split shows. */
function currentProject(view: WindowView): string | null {
  const shown = view.splits[view.focused]?.tab;
  return view.tabs.find((tab) => tab.file.worktree === shown?.worktree)?.project ?? null;
}

/** Calls `onLanding` once per folder the core lands this Window on (`landing.at`). */
function useLanding(view: WindowView | null, onLanding: (reveal: Reveal) => void) {
  const landing = view?.landing;
  const landed = useRef<number | null>(null);
  const latest = useRef(onLanding);
  latest.current = onLanding;
  useEffect(() => {
    if (!landing || landed.current === landing.at) return;
    landed.current = landing.at;
    latest.current({ kind: "folder", worktree: landing.worktree, folder: landing.folder });
  }, [landing]);
}

/**
 * Keeps the view's `search.open` equal to whether the Search panel shows, so a relaunch runs
 * the search again only when it was open; the first view read reopens it.
 */
function useSearchOpen(view: WindowView | null, mode: Mode | null, setMode: (mode: Mode) => void) {
  const setSearch = useCommand((c) => c.windowViewSetSearch);
  const adopted = useRef(false);
  const open = view?.search.open ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: follows the panel and the stored flag.
  useEffect(() => {
    if (open === null) return;
    if (!adopted.current) {
      adopted.current = true;
      if (open) return setMode("search");
    }
    const showing = mode === "search";
    if (open !== showing) void setSearch.run({ open: showing });
  }, [open, mode]);
}
