import { useEffect, useRef, useState } from "react";
import {
  type MenuAction,
  type SearchChanges,
  useCommand,
  useCoreEvent,
  useResource,
  type WindowView,
  windowView,
} from "../core";
import { usePlaces } from "../files/places";
import { Reader } from "../reader/reader";
import { Tabs } from "../reader/tabs";
import { Spotlight, spotlightFieldFocused } from "../search/spotlight";
import { useNavigation } from "./navigation";
import { GitPanel, Sidebar } from "./panels";
import { Rail } from "./rail";
import { WindowPopover } from "./window-popover";
import "./shell.css";
import "./projects.css";

/** One Window: titlebar strip, rail, sidebar, reading area, the Git panel and the Spotlight. */
export function Shell() {
  const [navigation, navigate] = useNavigation();
  const [popover, setPopover] = useState(false);
  const [spotlight, setSpotlight] = useState(false);
  const [searchAsked, setSearchAsked] = useState(0);
  // The Project last picked in the rail: ⌘⌥F's fallback when no Split shows a file.
  const [lastProject, setLastProject] = useState<string | null>(null);
  const view = useResource(windowView);
  const setSearch = useCommand((c) => c.windowViewSetSearch);
  const setGit = useCommand((c) => c.windowViewGit);
  const hideApp = useCommand((c) => c.appHide);
  const git = view.status === "ready" ? view.data.git : null;
  const shown = view.status === "ready" ? (view.data.splits[view.data.focused]?.tab ?? null) : null;
  const gitOpen = git?.open ?? false;
  const toggleGit = () => void setGit.run(!gitOpen, null);
  const latestToggle = useRef(toggleGit);
  latestToggle.current = toggleGit;

  const ready = view.status === "ready" ? view.data : null;
  const places = usePlaces(ready?.sidebar.place ?? null);
  useSearchOpen(ready, spotlight);
  useEachNew(ready?.landing, (landing) =>
    navigate.revealInFiles({ worktree: landing.worktree, folder: landing.folder }),
  );
  useEachNew(ready?.addRequest, (request) => navigate.addProject(request));
  const focusSearch = () => {
    setSpotlight(true);
    setSearchAsked((asked) => asked + 1);
  };
  const askSearch = (changes: SearchChanges) => {
    focusSearch();
    void setSearch.run(changes);
  };

  // ⌘⇧F, ⌘⌥F and ⌘P reach the UI only as menu items, so a key never acts twice. The menu
  // bar icon and the Search hotkey ask through the view's `menuRequest` instead.
  const onMenu = (action: MenuAction) => {
    if (action === "settings") navigate.show("settings");
    else if (action === "newWindow") setPopover(true);
    else if (action === "searchAll") askSearch({ scope: { kind: "all" }, namesOnly: false });
    else if (action === "goToFile") askSearch({ namesOnly: true });
    else if (action === "searchProject") {
      if (view.status !== "ready") return;
      const current = currentProject(view.data) ?? lastProject;
      const { scope } = view.data.search;
      const on = scope.kind === "project" && scope.path === current;
      askSearch(
        current && !on ? { scope: { kind: "project", path: current } } : { scope: { kind: "all" } },
      );
    } else if (action.toggleSearch.wasActive && spotlightFieldFocused()) void hideApp.run();
    else focusSearch();
  };
  useCoreEvent("menuRequested", ({ action }) => onMenu(action));
  useEachNew(ready?.menuRequest, (request) => onMenu(request.action));
  // ⌘, is a menu item too (`settings` above); ⌘⇧G is not, so it is caught here.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || !event.shiftKey || event.altKey || event.ctrlKey) return;
      if (event.code !== "KeyG") return;
      latestToggle.current();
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
          mode={navigation?.mode ?? null}
          searchOpen={spotlight}
          onSearch={() => (spotlight ? setSpotlight(false) : focusSearch())}
          onMode={navigate.toggle}
          gitOpen={gitOpen}
          onGit={toggleGit}
          popover={popover}
          onPopover={() => setPopover((open) => !open)}
          onProject={(path) => {
            setLastProject(path);
            places.go({ kind: "project", path });
            navigate.show("files");
          }}
          onGroupMade={navigate.renameGroup}
        />
        {navigation && <Sidebar navigation={navigation} navigate={navigate} places={places} />}
        <Reader />
        {popover && <WindowPopover onClose={() => setPopover(false)} />}
        {spotlight && <Spotlight asked={searchAsked} onClose={() => setSpotlight(false)} />}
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

/**
 * Calls `on` once per request the core stores in this Window's view (a `landing`, an
 * `addRequest`, a `menuRequest`), told apart by its `at`.
 */
function useEachNew<T extends { at: number }>(stamped: T | undefined, on: (stamped: T) => void) {
  const handled = useRef<number | null>(null);
  const latest = useRef(on);
  latest.current = on;
  useEffect(() => {
    if (!stamped || handled.current === stamped.at) return;
    handled.current = stamped.at;
    latest.current(stamped);
  }, [stamped]);
}

/**
 * Keeps the view's `search.open` equal to whether the Spotlight shows, so a search runs only
 * while it does.
 */
function useSearchOpen(view: WindowView | null, showing: boolean) {
  const setSearch = useCommand((c) => c.windowViewSetSearch);
  const open = view?.search.open ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: follows the Spotlight and the stored flag.
  useEffect(() => {
    if (open !== null && open !== showing) void setSearch.run({ open: showing });
  }, [open, showing]);
}
