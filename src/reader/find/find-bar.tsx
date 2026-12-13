import { useEffect, useRef, useState } from "react";
import { Icon } from "../../shell/icons";

/** A Split's open Find: the query, and how many times ⌘F asked for it (each ask refocuses). */
export type Find = { query: string; asked: number };

/** Changes the Split's Find; null closes it. */
export type SetFind = (find: Find | null) => void;

/**
 * The match Find is on, and `step(±1)` to move it (wrapping). A new query starts at the first
 * match; `show` runs whenever the current match changes, to bring it into view.
 */
export function useCurrentMatch<T>(matches: T[], query: string, show: (match: T) => void) {
  const [at, setAt] = useState({ query, index: 0 });
  const index = at.query === query ? Math.min(at.index, matches.length - 1) : 0;
  const current = matches[index] ?? null;
  const latestShow = useRef(show);
  latestShow.current = show;
  useEffect(() => {
    if (current) latestShow.current(current);
  }, [current]);
  return {
    current,
    index,
    step(by: 1 | -1) {
      if (matches.length > 0)
        setAt({ query, index: (index + by + matches.length) % matches.length });
    },
  };
}

type FindBarProps = {
  find: Find;
  setFind: SetFind;
  count: number;
  /** The current match's index, from 0. */
  index: number;
  step: (by: 1 | -1) => void;
};

/** The find bar at the top right of a Split's body: Enter / ⇧Enter step, Esc closes. */
export function FindBar({ find, setFind, count, index, step }: FindBarProps) {
  const input = useRef<HTMLInputElement>(null);
  // Where focus was when Find opened, to go back to on close.
  const before = useRef(document.activeElement);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each ⌘F (a new `asked`) refocuses.
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, [find.asked]);
  const close = () => {
    setFind(null);
    if (before.current instanceof HTMLElement && before.current.isConnected) before.current.focus();
  };

  return (
    <search className="find">
      <input
        ref={input}
        value={find.query}
        placeholder="Find"
        aria-label="Find in file"
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => setFind({ ...find, query: event.target.value })}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter") step(event.shiftKey ? -1 : 1);
          else if (event.key === "Escape") close();
          else return;
          event.preventDefault();
        }}
      />
      <span className="count" aria-live="polite">
        {count > 0 ? `${index + 1} of ${count}` : find.query ? "No results" : ""}
      </span>
      <button
        type="button"
        className="btn ghost sm"
        title="Previous (⇧Enter)"
        aria-label="Previous match"
        disabled={count === 0}
        onClick={() => step(-1)}
      >
        <Icon name="up" />
      </button>
      <button
        type="button"
        className="btn ghost sm"
        title="Next (Enter)"
        aria-label="Next match"
        disabled={count === 0}
        onClick={() => step(1)}
      >
        <Icon name="down" />
      </button>
      <button
        type="button"
        className="btn ghost sm"
        title="Close (Esc)"
        aria-label="Close find"
        onClick={close}
      >
        <Icon name="x" />
      </button>
    </search>
  );
}
