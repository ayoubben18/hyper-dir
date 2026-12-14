import { useEffect, useRef, useState } from "react";
import type { Query } from "../../core";
import { Icon } from "../../shell/icons";

/** A Split's open Find: the query with its toggles, and how many times ⌘F asked for it (each ask refocuses). */
export type Find = Query & { asked: number };

/** Changes the Split's Find; null closes it. */
export type SetFind = (find: Find | null) => void;

/**
 * The match Find is on, and `step(±1)` to move it (wrapping). A new query (`key`) starts at
 * `start`, the first match by default; `show` runs whenever the current match changes, to
 * bring it into view.
 */
export function useCurrentMatch<T>(
  matches: readonly T[],
  key: string,
  show: (match: T) => void,
  start = 0,
) {
  const [at, setAt] = useState<{ key: string; index: number | null }>({ key, index: null });
  const index = Math.min(
    at.key === key && at.index !== null ? at.index : start,
    matches.length - 1,
  );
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
      if (matches.length > 0) setAt({ key, index: (index + by + matches.length) % matches.length });
    },
  };
}

/**
 * The room the Find bar covers at the top of its Split's view, with some air below it
 * (`.find` in reader.css). While Find is open the view leaves it clear, so a revealed match
 * never sits under the bar.
 */
export const FIND_ROOM = 48;

/** Find while closed: matches nothing. */
export const NO_QUERY: Query = { text: "", regex: false, matchCase: false, wholeWord: false };

/** One string per query and toggles, for `useCurrentMatch`. */
export function findKey({ text, regex, matchCase, wholeWord }: Query): string {
  return JSON.stringify([text, regex, matchCase, wholeWord]);
}

type FindBarProps = {
  find: Find;
  setFind: SetFind;
  count: number;
  /** Set when the Regex pattern does not compile. */
  invalid: string | null;
  /** The current match's index, from 0. */
  index: number;
  step: (by: 1 | -1) => void;
};

/** The find bar at the top right of a Split's body: Enter / ⇧Enter step, Esc closes. */
export function FindBar({ find, setFind, count, invalid, index, step }: FindBarProps) {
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
        value={find.text}
        placeholder="Find"
        aria-label="Find in file"
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => setFind({ ...find, text: event.target.value })}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter") step(event.shiftKey ? -1 : 1);
          else if (event.key === "Escape") close();
          else return;
          event.preventDefault();
        }}
      />
      <Toggles query={find} onChange={(toggles) => setFind({ ...find, ...toggles })} />
      <span
        className={invalid ? "count bad" : "count"}
        aria-live="polite"
        title={invalid ?? undefined}
      >
        {invalid
          ? "Invalid pattern"
          : count > 0
            ? `${index + 1} of ${count}`
            : find.text
              ? "No results"
              : ""}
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

type Toggle = "matchCase" | "wholeWord" | "regex";

const TOGGLES: [Toggle, string, string][] = [
  ["matchCase", "Aa", "Match case"],
  ["wholeWord", "ab", "Whole word"],
  ["regex", ".*", "Regex"],
];

/** Match case, Whole word and Regex, as small pressed-or-not buttons; Find's and Search's. */
export function Toggles({
  query,
  onChange,
  disabled,
}: {
  query: Pick<Query, Toggle>;
  onChange: (toggles: Partial<Pick<Query, Toggle>>) => void;
  disabled?: boolean;
}) {
  return (
    <span className="toggles">
      {TOGGLES.map(([toggle, glyph, label]) => (
        <button
          key={toggle}
          type="button"
          className="tgl"
          aria-pressed={query[toggle]}
          aria-label={label}
          title={label}
          disabled={disabled}
          onClick={() => onChange({ [toggle]: !query[toggle] })}
        >
          {glyph}
        </button>
      ))}
    </span>
  );
}
