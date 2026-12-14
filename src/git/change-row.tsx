import { type Against, type Change, type Letter, type Lines, useCommand } from "../core";
import { FileIcon } from "../file-icons";
import { changeName, letterClass } from "./changes";
import { LineCounts, StatusLetter } from "./marks";

type ChangeRowProps = {
  worktree: string;
  change: Change;
  /** The letter and counts this list shows: one side's, or the Change's own. */
  letter: Letter;
  lines: Lines | null;
  /** `staged`, `not staged`…, for the letter's title. */
  side?: string;
  /** The Diff this list's row opens. */
  against: Against;
  /** The focused Split shows this file. */
  on: boolean;
};

/** One changed file. A click opens its Diff as a tree click opens a file: the Preview tab, kept on a double-click. */
export function ChangeRow({ worktree, change, letter, lines, side, against, on }: ChangeRowProps) {
  const open = useCommand((c) => c.windowViewOpen);
  const pick = (keep: boolean) =>
    void open.run({
      worktree,
      path: change.path,
      line: null,
      where: "here",
      keep,
      view: "diff",
      against,
    });
  return (
    <button
      type="button"
      className={["tr", letterClass(letter), on && "on"].filter(Boolean).join(" ")}
      title={change.path}
      onClick={() => pick(false)}
      onDoubleClick={() => pick(true)}
    >
      <ChangedFile change={change} letter={letter} lines={lines} side={side} />
    </button>
  );
}

/** A changed file's letter, icon, name, folder hint and counts: a row's inside. */
export function ChangedFile({
  change,
  letter,
  lines,
  side,
}: {
  change: Pick<Change, "path" | "from">;
  letter: Letter;
  lines: Lines | null;
  side?: string;
}) {
  const { name, folder } = changeName(change);
  return (
    <>
      <StatusLetter letter={letter} side={side} />
      <FileIcon name={change.path.slice(change.path.lastIndexOf("/") + 1)} />
      <span className="nm">{name}</span>
      {folder && (
        <span className="dir-t">
          <span>{folder}</span>
        </span>
      )}
      <LineCounts lines={lines} />
    </>
  );
}
