import { useEffect, useRef } from "react";
import type { Query, TabFile } from "../../core";
import { tabKey } from "../labels";

// Asked by file, until the Split that shows it takes the ask.
const asks = new Map<string, Query>();
const listeners = new Set<() => void>();

/** Fills the Find bar of whichever Split shows `file` next (a search result being opened). */
export function askFind(file: TabFile, query: Query) {
  asks.set(tabKey(file), query);
  for (const listener of listeners) listener();
}

/** Calls `take` with the query asked for `file`, once, while `file` is shown. */
export function useAskedFind(file: TabFile | null, take: (query: Query) => void) {
  const latest = useRef(take);
  latest.current = take;
  const key = file ? tabKey(file) : null;
  useEffect(() => {
    if (key === null) return;
    const check = () => {
      const query = asks.get(key);
      if (!query) return;
      asks.delete(key);
      latest.current(query);
    };
    check();
    listeners.add(check);
    return () => {
      listeners.delete(check);
    };
  }, [key]);
}
