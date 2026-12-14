import { useEffect, useState } from "react";
import type {
  Cap,
  Hit,
  LineMatch,
  Query,
  Search_Serialize,
  SearchChanges_Deserialize,
  SearchEntry,
  SearchPatch,
  SearchScope,
  Span,
  Status,
} from "./bindings";
import { useCore } from "./provider";
import { defineResource } from "./resource";

export type { Cap, Hit, LineMatch, Query, SearchEntry, SearchPatch, SearchScope, Span, Status };
export type Search = Search_Serialize;
export type SearchChanges = SearchChanges_Deserialize;

/** The calling Window's results: every entry by key, and how the run stands. */
export type SearchResults = {
  revision: number;
  run: number;
  seq: number;
  entries: ReadonlyMap<string, SearchEntry>;
  status: Status;
};

/** The calling Window's search results, patched as its run finds them; read only this Window's. */
export const searchResults = defineResource({
  read: async (commands) => {
    const read = await commands.searchResults();
    if (read.status === "error") return read;
    const { entries, ...rest } = read.data;
    return { status: "ok", data: { ...rest, entries: keyed(entries) } } as const;
  },
  event: "searchPatch",
  fold: (held: SearchResults, patch) => {
    const older = patch.run < held.run || (patch.run === held.run && patch.seq <= held.seq);
    if (older) return held;
    const entries = new Map(patch.reset ? [] : held.entries);
    let status = patch.reset ? ({ kind: "idle" } as Status) : held.status;
    for (const op of patch.ops) {
      if (op.op === "upsert") entries.set(op.entry.key, op.entry);
      else if (op.op === "remove") entries.delete(op.key);
      else status = op.status;
    }
    return { revision: patch.revision, run: patch.run, seq: patch.seq, entries, status };
  },
});

function keyed(entries: SearchEntry[]): Map<string, SearchEntry> {
  return new Map(entries.map((entry) => [entry.key, entry]));
}

/** Find's answer for some lines: the matches, or why the pattern is invalid. */
export type FoundInLines = { matches: LineMatch[]; invalid: string | null };

const NONE: FoundInLines = { matches: [], invalid: null };

/**
 * The matches of `query` in `lines`, from the core's matcher (the one content search uses).
 * Until the answer for new `lines` arrives it is empty; for a new query over the same lines
 * the last answer stays, so the marks do not flicker.
 */
export function useFoundInLines(lines: readonly string[] | null, query: Query): FoundInLines {
  const core = useCore();
  const [found, setFound] = useState<{ lines: readonly string[] | null; found: FoundInLines }>({
    lines: null,
    found: NONE,
  });
  const { text, regex, matchCase, wholeWord } = query;
  useEffect(() => {
    if (!lines || text === "") {
      setFound({ lines, found: NONE });
      return;
    }
    let current = true;
    const query = { text, regex, matchCase, wholeWord };
    void core.commands.searchInLines([...lines], query).then((result) => {
      if (!current) return;
      if (result.status === "error") return setFound({ lines, found: NONE });
      const answer = result.data;
      setFound({
        lines,
        found:
          answer.kind === "found"
            ? { matches: answer.matches, invalid: null }
            : { matches: [], invalid: answer.message },
      });
    });
    return () => {
      current = false;
    };
  }, [core, lines, text, regex, matchCase, wholeWord]);
  return found.lines === lines && text !== "" ? found.found : NONE;
}
