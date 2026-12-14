// @vitest-environment happy-dom
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, expect, test } from "vitest";
import { CoreProvider, type FileDiff, fakeCore, fileDiff, useResource } from ".";

afterEach(cleanup);

const unchanged = (revision: number): FileDiff => ({
  revision,
  kind: { kind: "noChanges" },
  old: null,
  new: null,
  hunks: [],
  added: 0,
  removed: 0,
  mode: null,
});

const changed = (
  worktree: string,
  files: string[],
  signal: { git?: boolean; rescan?: boolean },
) => ({
  project: "/code/app",
  worktree,
  files,
  git: signal.git ?? false,
  rescan: signal.rescan ?? false,
});

test("a Diff reads again when its file, its rename's old path or git state changes in its Worktree, and only then", async () => {
  let reads = 0;
  const core = fakeCore({ fileDiffGet: () => unchanged(++reads) });
  renderHook(
    () =>
      useResource(fileDiff, {
        worktree: "/code/app",
        path: "src/new.ts",
        from: "lib/old.ts",
        against: "all",
      }),
    {
      wrapper: ({ children }: { children: ReactNode }) => (
        <CoreProvider core={core}>{children}</CoreProvider>
      ),
    },
  );
  await waitFor(() => expect(reads).toBe(1));
  const emit = (change: ReturnType<typeof changed>) =>
    act(async () => core.emit("worktreeChanged", change));

  await emit(changed("/code/app", ["src/other.ts"], {}));
  await emit(changed("/code/app-feat", ["src/new.ts"], { git: true }));
  expect(reads).toBe(1);

  const stale = [
    changed("/code/app", ["src/new.ts"], {}),
    changed("/code/app", ["src"], {}),
    changed("/code/app", ["lib/old.ts"], {}),
    changed("/code/app", [], { git: true }),
    changed("/code/app", [], { rescan: true }),
  ];
  for (const [i, change] of stale.entries()) {
    await emit(change);
    await waitFor(() => expect(reads).toBe(i + 2));
  }
});
