// @vitest-environment happy-dom
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CoreProvider, fakeCore, type Registry, type WindowView } from "../core";
import { Shell } from "./shell";

afterEach(cleanup);

const empty: Registry = { projects: [], groups: [], lastGroupId: 0, revision: 1 };

const view = (revision: number, requests: Partial<WindowView> = {}): WindowView => ({
  revision,
  expanded: {},
  sidebar: { place: { kind: "projects" }, pins: [], recents: [], openGroups: [] },
  tabs: [],
  splits: [
    { tab: null, top: 1, line: null, mode: "rendered", view: "file", against: "all", style: null },
  ],
  focused: 0,
  git: { open: false, worktree: null },
  search: {
    open: false,
    query: "",
    namesOnly: false,
    regex: false,
    matchCase: false,
    wholeWord: false,
    scope: { kind: "all" },
  },
  visibility: { projects: { kind: "all", hidden: [] }, worktrees: { kind: "all", hidden: [] } },
  shown: [],
  ...requests,
});

test("an add request in the Window view opens the add card on its folder and inspects it once per request", async () => {
  const registryInspect = vi.fn(() => ({
    path: "/code/notes",
    name: "notes",
    worktrees: [],
    resolvedFrom: null,
  }));
  const core = fakeCore({
    windowViewGet: () => view(1, { addRequest: { folder: "/code/notes", at: 7 } }),
    registryGet: () => empty,
    registryInspect,
  });
  render(
    <CoreProvider core={core}>
      <Shell />
    </CoreProvider>,
  );

  const field = await screen.findByRole("textbox", { name: "Folder path" });
  expect((field as HTMLInputElement).value).toBe("/code/notes");
  await waitFor(() => expect(registryInspect).toHaveBeenCalledWith("/code/notes"));

  act(() =>
    core.emit("windowViewChanged", view(2, { addRequest: { folder: "/code/notes", at: 7 } })),
  );
  await act(async () => {});
  expect(registryInspect).toHaveBeenCalledTimes(1);

  act(() =>
    core.emit("windowViewChanged", view(3, { addRequest: { folder: "/code/notes", at: 8 } })),
  );
  await waitFor(() => expect(registryInspect).toHaveBeenCalledTimes(2));
});

test("the Search hotkey opens Search with its field focused, and pressed again from that field hides the app, once per request", async () => {
  const appHide = vi.fn(() => null);
  const core = fakeCore({
    windowViewGet: () => view(1),
    registryGet: () => empty,
    searchResults: () => ({ revision: 1, run: 0, seq: 0, entries: [], status: { kind: "idle" } }),
    windowViewSetSearch: () => view(1),
    appHide,
  });
  render(
    <CoreProvider core={core}>
      <Shell />
    </CoreProvider>,
  );
  await act(async () => {});
  const toggle = (revision: number, wasActive: boolean, at: number) =>
    act(() =>
      core.emit(
        "windowViewChanged",
        view(revision, { menuRequest: { action: { toggleSearch: { wasActive } }, at } }),
      ),
    );

  toggle(2, true, 5);
  const field = await screen.findByRole("searchbox");
  await waitFor(() => expect(document.activeElement).toBe(field));
  expect(appHide).not.toHaveBeenCalled();

  toggle(3, true, 5);
  await act(async () => {});
  expect(appHide).not.toHaveBeenCalled();

  toggle(4, false, 6);
  await act(async () => {});
  expect(appHide).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(field);

  toggle(5, true, 7);
  await waitFor(() => expect(appHide).toHaveBeenCalledTimes(1));

  act(() => field.blur());
  toggle(6, true, 8);
  await waitFor(() => expect(document.activeElement).toBe(field));
  expect(appHide).toHaveBeenCalledTimes(1);
});
