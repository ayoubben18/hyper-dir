// @vitest-environment happy-dom
import { act, cleanup, render, renderHook, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, expect, test } from "vitest";
import {
  type Core,
  CoreProvider,
  type FakeCore,
  fakeCore,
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
