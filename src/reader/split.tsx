import { useEffect, useRef, useState } from "react";
import { type Registry, type Split, type SplitMode, useCommand, type WindowView } from "../core";
import { Icon } from "../shell/icons";
import { FileView } from "./file-view";
import type { Find } from "./find";
import { identityStyle, labelOf, sameFile } from "./labels";
import { isMarkdown } from "./markdown";

const MOST_SPLITS = 3;

type SplitPaneProps = { view: WindowView; registry: Registry; split: Split; index: number };

/** One Split: a header naming its file, then the file, or a chooser when it shows none. */
export function SplitPane({ view, registry, split, index }: SplitPaneProps) {
  const focus = useCommand((c) => c.windowViewFocus);
  const addSplit = useCommand((c) => c.windowViewSplit);
  const closeSplit = useCommand((c) => c.windowViewCloseSplit);
  const focused = view.focused === index;
  const tab = split.tab && view.tabs.find((t) => sameFile(t.file, split.tab));
  const label = tab && labelOf(registry, tab);
  const fileKey = tab ? `${tab.file.worktree}\n${tab.file.path}` : null;
  // Find belongs to the file it was opened on: showing another file closes it.
  const [find, setFindOn] = useState<(Find & { file: string }) | null>(null);
  const shownFind = find && find.file === fileKey ? find : null;
  const setFind = (next: Find | null) =>
    setFindOn(next && fileKey ? { ...next, file: fileKey } : null);
  useFindKey(focused && fileKey !== null, () => {
    if (!fileKey) return;
    setFindOn((open) => ({
      file: fileKey,
      query: open?.file === fileKey ? open.query : "",
      asked: (open?.asked ?? 0) + 1,
    }));
  });

  return (
    <section
      className={focused ? "pane focused" : "pane"}
      aria-label={label ? label.name : "Empty split"}
      onPointerDownCapture={() => {
        if (!focused) void focus.run(index);
      }}
    >
      <header className="pane-h">
        {tab && label ? (
          <div
            className="crumb"
            title={`${tab.file.worktree}/${tab.file.path}`}
            style={identityStyle(label)}
          >
            <span className="pdot" />
            <span className="proj">{label.project}</span>
            <span className="sep">›</span>
            <span className="wtb">
              <Icon name="branch" />
              <span>{label.worktree}</span>
            </span>
            <span className="sep">›</span>
            {label.folder && <span className="path">{label.folder}</span>}
            <b>{label.name}</b>
          </div>
        ) : (
          <div className="crumb">
            <b>Empty split</b>
          </div>
        )}
        <div className="pa">
          {tab && isMarkdown(tab.file.path) && <ModeSwitch mode={split.mode} index={index} />}
          <button
            type="button"
            className="btn ghost sm"
            disabled={view.splits.length >= MOST_SPLITS}
            title={view.splits.length >= MOST_SPLITS ? "Up to 3 splits" : "Split (⌘\\)"}
            onClick={() => void addSplit.run()}
          >
            <Icon name="split" />
            Split
          </button>
          {view.splits.length > 1 && (
            <button
              type="button"
              className="btn ghost sm"
              onClick={() => void closeSplit.run(index)}
            >
              <Icon name="x" />
              Close
            </button>
          )}
        </div>
      </header>
      <div className="pane-b">
        {tab ? (
          <FileView
            key={fileKey}
            file={tab.file}
            split={split}
            index={index}
            find={shownFind}
            setFind={setFind}
          />
        ) : (
          <Chooser view={view} registry={registry} index={index} />
        )}
      </div>
    </section>
  );
}

/** ⌘F opens (or refocuses) Find, while `active`: the focused Split showing a file. */
function useFindKey(active: boolean, open: () => void) {
  const latestOpen = useRef(open);
  latestOpen.current = open;
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
      if (event.code !== "KeyF") return;
      event.preventDefault();
      latestOpen.current();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [active]);
}

const MODES: [SplitMode, string][] = [
  ["rendered", "Rendered"],
  ["source", "Source"],
];

/** Rendered / Source, for a Markdown file. */
function ModeSwitch({ mode, index }: { mode: SplitMode; index: number }) {
  const setMode = useCommand((c) => c.windowViewSetMode);
  return (
    <fieldset className="seg sm" aria-label="Show as">
      {MODES.map(([option, text]) => (
        <label key={option}>
          <input
            type="radio"
            name={`mode-${index}`}
            checked={option === mode}
            onChange={() => void setMode.run(index, option)}
          />
          {text}
        </label>
      ))}
    </fieldset>
  );
}

/** The empty Split's offer: the Tabs no Split shows. */
function Chooser({
  view,
  registry,
  index,
}: {
  view: WindowView;
  registry: Registry;
  index: number;
}) {
  const focus = useCommand((c) => c.windowViewFocus);
  const open = useCommand((c) => c.windowViewOpen);
  const unshown = view.tabs.filter((tab) => !view.splits.some((s) => sameFile(s.tab, tab.file)));
  return (
    <div className="empty">
      <p>
        {unshown.length > 0
          ? "Choose a file for this split, or pick one in Files."
          : "Pick a file in Files to read it here."}
      </p>
      {unshown.length > 0 && (
        <div className="list">
          {unshown.map((tab) => {
            const label = labelOf(registry, tab);
            return (
              <button
                key={`${tab.file.worktree}\n${tab.file.path}`}
                type="button"
                className="pick"
                style={identityStyle(label)}
                onClick={async () => {
                  // The file lands in the focused Split, so this one takes focus first.
                  await focus.run(index);
                  void open.run({ ...tab.file, line: null, where: "here", keep: false });
                }}
              >
                <span className="pdot" />
                <span className="nm">{label.name}</span>
                <span className="dir-t">
                  {label.project} › {label.worktree} › {label.folder}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
