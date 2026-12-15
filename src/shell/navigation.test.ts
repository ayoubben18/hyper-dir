// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { useNavigation } from "./navigation";

function navigation() {
  const hook = renderHook(() => useNavigation());
  return {
    now: () => hook.result.current[0],
    go: (intent: (navigate: ReturnType<typeof useNavigation>[1]) => void) =>
      act(() => intent(hook.result.current[1])),
  };
}

test("the sidebar opens on Files, and a rail button toggles its panel", () => {
  const { now, go } = navigation();
  expect(now()).toEqual({ mode: "files", reveal: null });

  go((n) => n.toggle("changes"));
  expect(now()).toEqual({ mode: "changes" });
  go((n) => n.toggle("changes"));
  expect(now()).toBeNull();
  go((n) => n.show("settings"));
  go((n) => n.show("settings"));
  expect(now()).toEqual({ mode: "settings" });
});

test("leaving a panel drops where it pointed: its reveal and its add card", () => {
  const { now, go } = navigation();
  go((n) => n.revealInFiles({ worktree: "/code/app", folder: "src" }));
  expect(now()).toEqual({ mode: "files", reveal: { worktree: "/code/app", folder: "src" } });
  go((n) => n.toggle("projects"));
  go((n) => n.toggle("files"));
  expect(now()).toEqual({ mode: "files", reveal: null });

  const request = { folder: "/code/notes", at: 3 };
  go((n) => n.addProject(request));
  expect(now()).toEqual({ mode: "projects", adding: { request }, reveal: null, renaming: null });
  go((n) => n.toggle("files"));
  go((n) => n.toggle("projects"));
  expect(now()).toEqual({ mode: "projects", adding: null, reveal: null, renaming: null });
});

test("adding a Project closes the add card and points the Projects panel at its card", () => {
  const { now, go } = navigation();
  go((n) => n.addProject());
  expect(now()).toEqual({
    mode: "projects",
    adding: { request: null },
    reveal: null,
    renaming: null,
  });
  go((n) => n.revealProject("/code/app"));
  expect(now()).toEqual({ mode: "projects", adding: null, reveal: "/code/app", renaming: null });

  go((n) => n.addProject());
  go((n) => n.closeAddCard());
  expect(now()).toEqual({ mode: "projects", adding: null, reveal: null, renaming: null });
  go((n) => n.toggle("settings"));
  go((n) => n.closeAddCard());
  expect(now()).toEqual({ mode: "settings" });
});
