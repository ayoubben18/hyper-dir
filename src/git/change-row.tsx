import type { Change, Letter, Lines } from "../core";
import { useCommand } from "../core";
import { openFromList } from "../reader/labels";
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
  /** The focused Split shows this file. */
  on: boolean;
};

/** One changed file. A click opens it as a tree click does; a deleted file has nothing to open yet. */
export function ChangeRow({ worktree, change, letter, lines, side, on }: ChangeRowProps) {
  const open = useCommand((c) => c.windowViewOpen);
  const { name, folder } = changeName(change);
  const deleted = letter === "D";
  const pick = (keep: boolean) =>
    void open.run(openFromList({ worktree, path: change.path }, keep));
  const classes = ["tr", letterClass(letter), on && "on", deleted && "gone"];
  return (
    <button
      type="button"
      className={classes.filter(Boolean).join(" ")}
      disabled={deleted}
      title={deleted ? "Diff arrives with the diff viewer" : change.path}
      onClick={() => pick(false)}
      onDoubleClick={() => pick(true)}
    >
      <StatusLetter letter={letter} side={side} />
      <span className="nm">{name}</span>
      {folder && <span className="dir-t">{folder}</span>}
      <LineCounts lines={lines} />
    </button>
  );
}
