import { type ReactNode, type RefObject, useEffect, useRef, useState } from "react";
import {
  type Against,
  type Change,
  type DiffKind,
  type DiffStyle,
  type FileContent,
  type FileDiff,
  fileDiff,
  type Letter,
  type ModeChange,
  type Split,
  settings,
  type TabFile,
  useCommand,
  useResource,
} from "../../core";
import { LineCounts, StatusLetter } from "../../git/marks";
import { Note, sizeText } from "../file-view";
import type { Find, SetFind } from "../find";
import { languageOf } from "../highlight";
import { Seg } from "../seg";
import { TextDiff } from "./text-diff";
import type { Unfolded } from "./unfolded";
import "./diff.css";

export { type Unfolded, useUnfolded } from "./unfolded";

/** Narrower than this, a Split shows side by side as unified. */
const SIDE_BY_SIDE_MIN = 620;

type DiffViewProps = {
  file: TabFile;
  split: Split;
  index: number;
  focused: boolean;
  /** The file's Change in git status, if it still has one. */
  change: Change | undefined;
  unfolded: Unfolded;
  find: Find | null;
  setFind: SetFind;
};

/** A Split's Diff: a bar naming the Change, then its lines, images, or a note saying why not. */
export function DiffView(props: DiffViewProps) {
  const { file, split, change } = props;
  const read = useResource(fileDiff, {
    worktree: file.worktree,
    path: file.path,
    from: change?.from ?? null,
    against: split.against,
  });
  const prefs = useResource(settings);
  const box = useRef<HTMLDivElement>(null);
  const narrow = useNarrow(box);
  const style = split.style ?? (prefs.status === "ready" ? prefs.data.diffStyle : "unified");
  return (
    <div ref={box} className="diff">
      {read.status === "error" && <Note text={`Not read: ${read.error.message}`} />}
      {read.status === "ready" && (
        <DiffBody {...props} diff={read.data} style={style} narrow={narrow} />
      )}
    </div>
  );
}

function DiffBody({
  diff,
  style,
  narrow,
  ...props
}: DiffViewProps & { diff: FileDiff; style: DiffStyle; narrow: boolean }) {
  const { file, split, index } = props;
  const setView = useCommand((c) => c.windowViewSplitView);
  const bar = (children?: ReactNode) => (
    <DiffBar diff={diff} {...props}>
      {children}
    </DiffBar>
  );
  const { kind, old, new: next, mode } = diff;
  const sides = [old, next].filter((side) => side !== null);

  if (kind.kind === "noChanges") {
    return (
      <Note text="No changes left in this file.">
        <button
          type="button"
          className="btn sm"
          onClick={() => void setView.run(index, "file", split.against, split.style)}
        >
          Show file
        </button>
      </Note>
    );
  }
  if (kind.kind === "submodule") {
    return withBar(
      bar(),
      <Note text={`Submodule moved ${short(kind.old)} → ${short(kind.new)}.`} />,
    );
  }
  if (kind.kind === "modeOnly" && mode) return withBar(bar(), <Note text={modeText(mode)} />);
  if (sides.some((side) => side.kind === "tooLarge")) {
    return withBar(bar(), <Note text={`Too large to show, ${sizes(old, next)}.`} reveal={file} />);
  }
  if (sides.every((side) => side.kind === "image")) {
    return withBar(bar(), <Images old={old} next={next} />);
  }
  if (sides.some((side) => side.kind !== "text")) {
    return withBar(
      bar(),
      <Note text={`Binary file changed, ${sizes(old, next)}.`} reveal={file} />,
    );
  }
  const [before, after] = [old, next].map((side) => (side?.kind === "text" ? side : null));
  const plain = before?.plain || after?.plain;
  const sideBySide = style === "sideBySide" && !narrow;
  return (
    <TextDiff
      {...props}
      diff={diff}
      oldText={before?.text ?? ""}
      newText={after?.text ?? ""}
      language={plain ? null : languageOf(file.path)}
      style={style}
      sideBySide={sideBySide}
      bar={bar}
      notes={
        <>
          {style === "sideBySide" && narrow && (
            <p className="sbs-note">
              This split is too narrow for side by side, so the diff is unified.
            </p>
          )}
          {mode && <Note text={modeText(mode)} />}
          {(before?.lossy || after?.lossy) && (
            <Note text="Not valid UTF-8: some characters are shown as �." />
          )}
          {plain && <Note text="Too large to colour, so shown plain." />}
        </>
      }
    />
  );
}

function withBar(bar: ReactNode, body: ReactNode) {
  return (
    <>
      {bar}
      {body}
    </>
  );
}

const AGAINST: [Against, string][] = [
  ["all", "All"],
  ["staged", "Staged"],
  ["notStaged", "Not staged"],
];

/**
 * The Diff bar: the Change's letter, a rename's `old → new` or "Conflict", All / Staged /
 * Not staged when the file is in both lists, the counts, then what the view adds (`children`).
 */
function DiffBar({
  diff,
  file,
  split,
  index,
  change,
  children,
}: DiffViewProps & { diff: FileDiff; children?: ReactNode }) {
  const setView = useCommand((c) => c.windowViewSplitView);
  const both = change?.staged && change.unstaged && diff.kind.kind !== "conflicted";
  const what = [
    diff.kind.kind === "renamed" && `${diff.kind.from} → ${file.path}`,
    diff.kind.kind === "conflicted" && "Conflict",
    !both && split.against !== "all" && AGAINST.find(([a]) => a === split.against)?.[1],
  ].filter(Boolean);
  const letter = letterOf(diff.kind);
  return (
    <div className="diff-sum">
      {letter && <StatusLetter letter={letter} />}
      {what.length > 0 && <span className="what">{what.join(", ")}</span>}
      {both && (
        <Seg
          label="Which changes"
          name={`against-${index}`}
          value={split.against}
          options={AGAINST}
          onChange={(against) => void setView.run(index, "diff", against, split.style)}
        />
      )}
      {diff.added + diff.removed > 0 && (
        <LineCounts lines={{ added: diff.added, removed: diff.removed }} />
      )}
      {children}
    </div>
  );
}

function Images({ old, next }: { old: FileContent | null; next: FileContent | null }) {
  return (
    <div className="diff-images">
      {(
        [
          ["Before", old],
          ["After", next],
        ] as const
      ).map(([title, side]) => (
        <figure key={title}>
          <figcaption>{title}</figcaption>
          {side?.kind === "image" ? (
            <>
              {/* A data: URL only, so an SVG renders as an image and never runs. */}
              <img src={`data:${side.mime};base64,${side.base64}`} alt={title} />
              <small>{sizeText(sizeOf(side))}</small>
            </>
          ) : (
            <small>None</small>
          )}
        </figure>
      ))}
    </div>
  );
}

/** True while the element is narrower than side by side needs. */
function useNarrow(box: RefObject<HTMLElement | null>): boolean {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const at = box.current;
    if (!at) return;
    const observer = new ResizeObserver(([entry]) =>
      setNarrow(entry.contentRect.width < SIDE_BY_SIDE_MIN),
    );
    observer.observe(at);
    return () => observer.disconnect();
  }, [box]);
  return narrow;
}

const LETTERS: Partial<Record<DiffKind["kind"], Letter>> = {
  changed: "M",
  modeOnly: "M",
  submodule: "M",
  added: "A",
  untracked: "?",
  deleted: "D",
  renamed: "R",
  conflicted: "U",
};

function letterOf(kind: DiffKind): Letter | undefined {
  return LETTERS[kind.kind];
}

function short(sha: string | null): string {
  return sha ? sha.slice(0, 7) : "none";
}

function modeText(mode: ModeChange): string {
  return `File mode changed ${mode.old.slice(-3)} → ${mode.new.slice(-3)}.`;
}

/** Both sides' sizes, `old → new`, or the one side there is. */
function sizes(old: FileContent | null, next: FileContent | null): string {
  const [a, b] = [old, next].map((side) => (side ? sizeText(sizeOf(side)) : null));
  return a && b ? `${a} → ${b}` : (a ?? b ?? "");
}

function sizeOf(content: FileContent): number | null {
  switch (content.kind) {
    case "binary":
    case "tooLarge":
      return content.size;
    case "image":
      return (
        Math.floor((content.base64.length * 3) / 4) - (content.base64.match(/=*$/)?.[0].length ?? 0)
      );
    case "text":
      return new TextEncoder().encode(content.text).length;
    case "missing":
      return null;
  }
}
