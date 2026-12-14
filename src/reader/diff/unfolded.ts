import { useState } from "react";

/** The folds opened in a Diff, kept while its Split shows the same file and Diff. */
export type Unfolded = { opened: ReadonlySet<number>; open(from: number): void };

const NONE_OPENED: ReadonlySet<number> = new Set();

/** Opened folds by `key` (the file and its Diff); another key starts with every fold closed. */
export function useUnfolded(key: string | null): Unfolded {
  const [state, setState] = useState({ key, opened: NONE_OPENED });
  return {
    opened: state.key === key ? state.opened : NONE_OPENED,
    open: (from) =>
      setState((held) => ({
        key,
        opened: new Set(held.key === key ? held.opened : []).add(from),
      })),
  };
}
