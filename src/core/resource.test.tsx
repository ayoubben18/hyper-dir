// @vitest-environment happy-dom
import { act, cleanup, render, renderHook, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, expect, test } from "vitest";
import {
  type Core,
  CoreProvider,
  type FakeCore,
  fakeCore,
  file,
  type GitStatus,
  type GitStatuses,
  gitStatus,
  type ReadFile,
  type Result,
  type Settings,
  settings,
  useCommand,
  useResource,
} from ".";

afterEach(cleanup);

const saved = (revision: number, density: Settings["density"] = "normal"): Settings => ({
  appearance: "system",
  density,
  textSize: "medium",
  lightTheme: "builtin/light",
  terminalApp: "",
  diffStyle: "unified",
  searchHotkey: "Ctrl+Alt+Space",
  launchAtLogin: false,
  zoom: 100,
  darkTheme: "builtin/dark",
  revision,
});

function providedBy(core: Core) {
  return ({ children }: { children: ReactNode }) => (
    <CoreProvider core={core}>{children}</CoreProvider>
  );
}

function readyData<T>(state: { status: string; data?: T }): T | undefined {
  return state.status === "ready" ? state.data : undefined;
}

function DensityLine({ label }: { label: string }) {
  const state = useResource(settings);
  return <p>{`${label}: ${readyData(state)?.density ?? "…"}`}</p>;
}

function TwoUsers({ core, second }: { core: Core; second: boolean }) {
  return (
    <CoreProvider core={core}>
      <DensityLine label="first" />
      {second && <DensityLine label="second" />}
    </CoreProvider>
  );
}

test("a payload no newer than the held revision is dropped", async () => {
  const core = fakeCore({ settingsGet: () => saved(5) });
  const { result } = renderHook(() => useResource(settings), { wrapper: providedBy(core) });
  await waitFor(() => expect(readyData(result.current)?.revision).toBe(5));

  act(() => core.emit("settingsChanged", saved(4, "roomy")));
  act(() => core.emit("settingsChanged", saved(5, "roomy")));
  expect(readyData(result.current)).toEqual(saved(5));

  act(() => core.emit("settingsChanged", saved(6, "roomy")));
  expect(readyData(result.current)).toEqual(saved(6, "roomy"));
});

test("a change made while the first read is in flight is not lost", async () => {
  // The read answers with revision 1, but revision 2 was saved and emitted before it returned.
  const core: FakeCore = fakeCore({
    settingsGet: () => {
      core.emit("settingsChanged", saved(2, "compact"));
      return saved(1);
    },
  });

  const { result } = renderHook(() => useResource(settings), { wrapper: providedBy(core) });

  await waitFor(() => expect(result.current.status).toBe("ready"));
  expect(readyData(result.current)).toEqual(saved(2, "compact"));
});

test("components using one resource share one listener, closed when the last unmounts", async () => {
  const fake = fakeCore({ settingsGet: () => saved(1) });
  let opened = 0;
  let closed = 0;
  const core: Core = {
    commands: fake.commands,
    async listen(name, handler) {
      const listening = await fake.listen(name, handler);
      if (listening.status === "error") return listening;
      opened++;
      return {
        status: "ok",
        data: () => {
          closed++;
          listening.data();
        },
      };
    },
  };

  const view = render(<TwoUsers core={core} second />);
  await screen.findByText("second: normal");
  act(() => fake.emit("settingsChanged", saved(2, "roomy")));
  expect(screen.getByText("first: roomy")).toBeTruthy();
  expect(screen.getByText("second: roomy")).toBeTruthy();
  expect(opened).toBe(1);

  view.rerender(<TwoUsers core={core} second={false} />);
  expect(closed).toBe(0);

  view.unmount();
  expect(closed).toBe(1);
});

test("a failed read arrives as an error state instead of throwing", async () => {
  const core = fakeCore({ settingsGet: () => saved(1) });
  core.fail("settingsGet", { kind: "io", message: "disk unavailable" });

  const { result } = renderHook(() => useResource(settings), { wrapper: providedBy(core) });

  await waitFor(() =>
    expect(result.current).toEqual({
      status: "error",
      error: { kind: "io", message: "disk unavailable" },
    }),
  );
});

test("a failed command surfaces as the command's error instead of throwing", async () => {
  const core = fakeCore({ settingsUpdate: () => saved(2) });
  core.fail("settingsUpdate", { kind: "io", message: "read-only volume" });
  const { result } = renderHook(() => useCommand((c) => c.settingsUpdate), {
    wrapper: providedBy(core),
  });

  let outcome: unknown;
  await act(async () => {
    outcome = await result.current.run({ density: "roomy" });
  });

  const error = { kind: "io", message: "read-only volume" };
  expect(outcome).toEqual({ status: "error", error });
  expect(result.current.error).toEqual(error);
  expect(result.current.pending).toBe(false);
});

const readme = { worktree: "/code/app", path: "README.md" };

const textOf = (revision: number, text: string): ReadFile => ({
  revision,
  content: { kind: "text", text, lossy: false, plain: false },
});

const changed = (files: string[]) => ({
  project: "/code/app",
  worktree: "/code/app",
  files,
  git: false,
  rescan: false,
});

function shownText(state: { status: string; data?: ReadFile }): string | undefined {
  const content = readyData(state)?.content;
  return content?.kind === "text" ? content.text : undefined;
}

test("a signal that makes a resource stale re-reads it, and one that does not leaves it", async () => {
  let reads = 0;
  const core = fakeCore({ fileRead: () => textOf(++reads, `read ${reads}`) });
  const { result } = renderHook(() => useResource(file, readme), { wrapper: providedBy(core) });
  await waitFor(() => expect(shownText(result.current)).toBe("read 1"));

  await act(async () => core.emit("worktreeChanged", changed(["docs/other.md"])));
  expect(reads).toBe(1);

  await act(async () => core.emit("worktreeChanged", changed(["README.md"])));
  await waitFor(() => expect(shownText(result.current)).toBe("read 2"));
});

test("signals during a read collapse into one more read, and an older answer is dropped", async () => {
  const fake = fakeCore();
  const answers: ((read: Result<ReadFile>) => void)[] = [];
  const core: Core = {
    listen: fake.listen,
    commands: {
      fileRead: () => new Promise<Result<ReadFile>>((answer) => answers.push(answer)),
    } as unknown as Core["commands"],
  };
  const { result } = renderHook(() => useResource(file, readme), { wrapper: providedBy(core) });
  await waitFor(() => expect(answers).toHaveLength(1));

  for (let i = 0; i < 3; i++) fake.emit("worktreeChanged", changed(["README.md"]));
  await act(async () => answers[0]({ status: "ok", data: textOf(2, "newer") }));
  await waitFor(() => expect(answers).toHaveLength(2));
  expect(shownText(result.current)).toBe("newer");

  await act(async () => answers[1]({ status: "ok", data: textOf(1, "older") }));
  expect(shownText(result.current)).toBe("newer");
  expect(answers).toHaveLength(2);
});

const statusOf = (worktree: string, revision: number, changed: string[]): GitStatus => ({
  project: "/code/app",
  worktree,
  revision,
  checked: 0,
  status: {
    head: { kind: "branch", name: "main" },
    upstream: null,
    changes: changed.map((path) => ({
      path,
      from: null,
      letter: "M",
      lines: null,
      staged: null,
      unstaged: null,
    })),
    total: changed.length,
  },
  operation: null,
  commits: [],
});

function changedBy(state: { status: string; data?: GitStatuses }): Record<string, string[]> {
  const worktrees = readyData(state)?.worktrees ?? [];
  return Object.fromEntries(
    worktrees.map((s) => [s.worktree, s.status.changes.map((change) => change.path)]),
  );
}

test("git status replaces one Worktree at a time, drops an older one, and keeps those sent before the read", async () => {
  const fake = fakeCore();
  let answer: ((read: Result<GitStatuses>) => void) | undefined;
  const core: Core = {
    listen: fake.listen,
    commands: {
      gitStatusGet: () => new Promise<Result<GitStatuses>>((resolve) => (answer = resolve)),
    } as unknown as Core["commands"],
  };
  const { result } = renderHook(() => useResource(gitStatus), { wrapper: providedBy(core) });
  await waitFor(() => expect(answer).toBeDefined());

  fake.emit("gitStatusChanged", statusOf("/code/app-feat", 6, ["feat.ts"]));
  fake.emit("gitStatusChanged", statusOf("/code/app", 4, ["stale.ts"]));
  const read = { revision: 5, worktrees: [statusOf("/code/app", 5, ["a.ts"])] };
  await act(async () => answer?.({ status: "ok", data: read }));
  await waitFor(() =>
    expect(changedBy(result.current)).toEqual({
      "/code/app": ["a.ts"],
      "/code/app-feat": ["feat.ts"],
    }),
  );

  act(() => fake.emit("gitStatusChanged", statusOf("/code/app", 7, ["b.ts"])));
  act(() => fake.emit("gitStatusChanged", statusOf("/code/app", 3, ["older.ts"])));
  expect(changedBy(result.current)).toEqual({
    "/code/app": ["b.ts"],
    "/code/app-feat": ["feat.ts"],
  });
});
