// @vitest-environment happy-dom
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, expect, test } from "vitest";
import {
  CoreProvider,
  fakeCore,
  type SearchEntry,
  type SearchResults,
  searchResults,
  useResource,
} from ".";
import type { SearchPatch, Status } from "./search";

afterEach(cleanup);

type ContentEntry = SearchEntry & { kind: "content" };

const contentIn = (path: string): ContentEntry => ({
  kind: "content",
  key: `c\n/code/app\n${path}\n0`,
  project: "/code/app",
  path,
  worktrees: ["/code/app"],
  hits: [{ line: 1, text: "needle", ranges: [{ start: 0, end: 6 }] }],
});

const a = contentIn("a.rs");
const b = contentIn("b.rs");
const c = contentIn("c.rs");

const patch = (run: number, seq: number, ops: SearchPatch["ops"], reset = false): SearchPatch => ({
  revision: 10 + seq,
  run,
  seq,
  reset,
  ops,
});

function held(state: { status: string; data?: SearchResults }) {
  const data = state.status === "ready" ? state.data : undefined;
  return {
    paths: [...(data?.entries.keys() ?? [])].map((key) => key.split("\n")[2]),
    status: data?.status,
  };
}

test("search results fold patches in run order: an older one is dropped, a reset replaces", async () => {
  const core = fakeCore({
    searchResults: () => ({
      revision: 1,
      run: 2,
      seq: 3,
      entries: [a],
      status: { kind: "running", files: 1 },
    }),
  });
  const { result } = renderHook(() => useResource(searchResults), {
    wrapper: ({ children }: { children: ReactNode }) => (
      <CoreProvider core={core}>{children}</CoreProvider>
    ),
  });
  await waitFor(() => expect(held(result.current).paths).toEqual(["a.rs"]));

  act(() => core.emit("searchPatch", patch(1, 9, [{ op: "upsert", entry: b }])));
  act(() => core.emit("searchPatch", patch(2, 3, [{ op: "upsert", entry: b }])));
  expect(held(result.current).paths).toEqual(["a.rs"]);

  const done: Status = { kind: "done", capped: [] };
  act(() =>
    core.emit(
      "searchPatch",
      patch(2, 4, [
        { op: "remove", key: a.key },
        { op: "upsert", entry: b },
        { op: "status", status: done },
      ]),
    ),
  );
  expect(held(result.current)).toEqual({ paths: ["b.rs"], status: done });

  const running = { kind: "running", files: 0 } as const;
  act(() =>
    core.emit(
      "searchPatch",
      patch(
        3,
        0,
        [
          { op: "upsert", entry: c },
          { op: "status", status: running },
        ],
        true,
      ),
    ),
  );
  expect(held(result.current)).toEqual({ paths: ["c.rs"], status: running });
});
