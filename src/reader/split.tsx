import { type ReactNode, useEffect, useRef, useState } from "react";
import {
  type Change,
  gitStatus,
  MOST_SPLITS,
  type Registry,
  type Split,
  type SplitMode,
  type SplitView,
  useCommand,
  useResource,
  type WindowView,
} from "../core";
import { FileIcon } from "../file-icons";
import { changeOf } from "../git/changes";
import { LineCounts } from "../git/marks";
import { Icon } from "../shell/icons";
import { DiffView, useUnfolded } from "./diff";
import { FileView } from "./file-view";
import { type Find, NO_QUERY, useAskedFind } from "./find";
import { drawnTabs, identityStyle, labelOf, sameFile, showHere, tabKey } from "./labels";
import { isMarkdown } from "./markdown";
import { type Compact, Seg } from "./seg";

type SplitPaneProps = { view: WindowView; registry: Registry; split: Split; index: number };

/** One Split: a header naming its file, then the file or its Diff, or a chooser when it shows none. */
export function SplitPane({ view, registry, split, index }: SplitPaneProps) {
  const focus = useCommand((c) => c.windowViewFocus);
  const addSplit = useCommand((c) => c.windowViewSplit);
  const closeSplit = useCommand((c) => c.windowViewCloseSplit);
  const focused = view.focused === index;
  const tab = split.tab && view.tabs.find((t) => sameFile(t.file, split.tab));
  const label = tab && labelOf(registry, tab);
  const fileKey = tab ? tabKey(tab.file) : null;
  const statuses = useResource(gitStatus);
  const change = tab && statuses.status === "ready" ? changeOf(statuses.data, tab.file) : undefined;
  const unfolded = useUnfolded(fileKey && `${fileKey}\n${split.against}`);
  // Find belongs to the file it was opened on: showing another file closes it.
  const [find, setFindOn] = useState<(Find & { file: string }) | null>(null);
  const shownFind = find && find.file === fileKey ? find : null;
  const setFind = (next: Find | null) =>
    setFindOn(next && fileKey ? { ...next, file: fileKey } : null);
  useFindKey(focused && fileKey !== null, () => {
    if (!fileKey) return;
    setFindOn((open) => ({
      ...(open?.file === fileKey ? open : NO_QUERY),
      file: fileKey,
      asked: (open?.asked ?? 0) + 1,
    }));
  });
  // A search result opened here fills Find with its query and toggles.
  useAskedFind(tab?.file ?? null, (query) => {
    if (!fileKey) return;
    setFindOn((open) => ({ ...query, file: fileKey, asked: (open?.asked ?? 0) + 1 }));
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
            <FileIcon name={label.name} />
            <b>{label.name}</b>
          </div>
        ) : (
          <div className="crumb">
            <b>Empty split</b>
          </div>
        )}
        <div className="pa">
          {tab && isMarkdown(tab.file.path) && split.view === "file" && (
            <ModeSwitch mode={split.mode} index={index} />
          )}
          {change && <ViewSwitch split={split} index={index} change={change} />}
          <button
            type="button"
            className="btn ghost sm"
            disabled={view.splits.length >= MOST_SPLITS}
            aria-label="Split"
            title={
              view.splits.length >= MOST_SPLITS ? `Up to ${MOST_SPLITS} splits` : "Split (⌘\\)"
            }
            onClick={() => void addSplit.run()}
          >
            <Icon name="split" />
            <span className="bl">Split</span>
          </button>
          {view.splits.length > 1 && (
            <button
              type="button"
              className="btn ghost sm"
              aria-label="Close split"
              title="Close split"
              onClick={() => void closeSplit.run(index)}
            >
              <Icon name="x" />
              <span className="bl">Close</span>
            </button>
          )}
        </div>
      </header>
      <div className="pane-b">
        {tab && split.view === "diff" ? (
          <DiffView
            key={fileKey}
            file={tab.file}
            split={split}
            index={index}
            focused={focused}
            change={change}
            unfolded={unfolded}
            find={shownFind}
            setFind={setFind}
          />
        ) : tab ? (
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

const MODES: [SplitMode, string, Compact][] = [
  ["rendered", "Rendered", { short: <Icon name="eye" />, title: "Rendered" }],
  ["source", "Source", { short: <code>{"</>"}</code>, title: "Source" }],
];

/** Rendered / Source, for a Markdown file. */
function ModeSwitch({ mode, index }: { mode: SplitMode; index: number }) {
  const setMode = useCommand((c) => c.windowViewSetMode);
  return (
    <Seg
      label="Show as"
      name={`mode-${index}`}
      value={mode}
      options={MODES}
      onChange={(option) => void setMode.run(index, option)}
    />
  );
}

/** File / Changes `+a −d`, while the Tab's file has Changes; the switch reads the whole Diff. */
function ViewSwitch({ split, index, change }: { split: Split; index: number; change: Change }) {
  const setView = useCommand((c) => c.windowViewSplitView);
  const counts = change.lines ? ` +${change.lines.added} −${change.lines.removed}` : "";
  const options: [SplitView, ReactNode, Compact][] = [
    ["file", "File", { short: <Icon name="files" />, title: "File" }],
    [
      "diff",
      <>
        Changes
        <LineCounts lines={change.lines} />
      </>,
      { short: <Icon name="diff" />, title: `Changes${counts}` },
    ],
  ];
  return (
    <Seg
      label="View"
      name={`view-${index}`}
      value={split.view}
      options={options}
      onChange={(view) => void setView.run(index, { view })}
    />
  );
}

/** The empty Split's offer: the drawn Tabs no Split shows. */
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
  const unshown = drawnTabs(view).filter(
    (tab) => !view.splits.some((s) => sameFile(s.tab, tab.file)),
  );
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
                key={tabKey(tab.file)}
                type="button"
                className="pick"
                style={identityStyle(label)}
                onClick={async () => {
                  // The file lands in the focused Split, so this one takes focus first.
                  await focus.run(index);
                  void open.run(showHere(tab.file));
                }}
              >
                <span className="pdot" />
                <FileIcon name={label.name} />
                <span className="nm">{label.name}</span>
                <span className="dir-t">
                  {[label.project, label.worktree, label.folder.slice(0, -1)]
                    .filter(Boolean)
                    .join(" › ")}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
