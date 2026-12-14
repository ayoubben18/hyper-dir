// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import {
  CoreProvider,
  type FakeCore,
  fakeCore,
  type Settings,
  type Theme,
  type ThemeColors,
  type ThemeKind,
  type Themes,
} from "../core";
import { SettingsPanel } from "./settings-panel";

afterEach(cleanup);

const chosen: Settings = {
  appearance: "dark",
  density: "normal",
  textSize: "medium",
  lightTheme: "paper",
  darkTheme: "ember",
  terminalApp: "",
  diffStyle: "unified",
  revision: 1,
};

function theme(id: string, kind: ThemeKind): Theme {
  return {
    id,
    name: id,
    kind,
    colors: {} as ThemeColors,
    fonts: { ui: "Geist Sans", code: "Geist Mono" },
  };
}

const listed: Themes = {
  revision: 1,
  entries: [
    { id: "builtin/light", name: "Light", kind: "light", status: "ok", problems: [] },
    { id: "builtin/dark", name: "Dark", kind: "dark", status: "ok", problems: [] },
    {
      id: "broken",
      name: "broken",
      kind: null,
      status: "invalid",
      problems: ["broken.json: line 4"],
    },
    { id: "night", name: "Night", kind: "dark", status: "ok", problems: [] },
    {
      id: "paper",
      name: "Paper",
      kind: "light",
      status: "ok",
      problems: ["accnt: unknown key, ignored", "Inter not installed, using Geist Sans"],
    },
    { id: "ember", name: "Ember", kind: "dark", status: "missing", problems: [] },
  ],
  light: theme("paper", "light"),
  dark: theme("builtin/dark", "dark"),
};

function renderPanel(core: FakeCore) {
  render(
    <CoreProvider core={core}>
      <SettingsPanel />
    </CoreProvider>,
  );
}

function optionsOf(picker: HTMLElement) {
  return within(picker)
    .getAllByRole("option")
    .map(
      (option) =>
        `${option.textContent}${(option as HTMLOptionElement).disabled ? " [disabled]" : ""}`,
    );
}

test("each Theme picker lists its kind with status labels and the chosen Theme's problems", async () => {
  renderPanel(fakeCore({ settingsGet: () => chosen, themesGet: () => listed }));

  const light = await screen.findByRole("combobox", { name: /^Light Theme/ });
  await waitFor(() => expect(optionsOf(light)).toHaveLength(3));
  expect(optionsOf(light)).toEqual(["Light", "broken (invalid) [disabled]", "Paper"]);
  const dark = screen.getByRole("combobox", { name: /^Dark Theme/ });
  expect(optionsOf(dark)).toEqual([
    "Dark",
    "broken (invalid) [disabled]",
    "Night",
    "Ember (file missing)",
  ]);
  expect(screen.getByText("accnt: unknown key, ignored")).toBeTruthy();
  expect(screen.getByText("Inter not installed, using Geist Sans")).toBeTruthy();
  expect(screen.queryByText("broken.json: line 4")).toBeNull();
});

test("choosing a Theme saves it, and the buttons start a Theme of the shown kind and open the folder", async () => {
  const settingsUpdate = vi.fn(() => ({ ...chosen, darkTheme: "night", revision: 2 }));
  const themeCreateFromCurrent = vi.fn(() => null);
  const themesOpenFolder = vi.fn(() => null);
  renderPanel(
    fakeCore({
      settingsGet: () => chosen,
      themesGet: () => listed,
      settingsUpdate,
      themeCreateFromCurrent,
      themesOpenFolder,
    }),
  );

  const dark = await screen.findByRole("combobox", { name: /^Dark Theme/ });
  await waitFor(() => expect(optionsOf(dark)).toHaveLength(4));
  fireEvent.change(dark, { target: { value: "night" } });
  await waitFor(() => expect(settingsUpdate).toHaveBeenCalledWith({ darkTheme: "night" }));

  fireEvent.click(screen.getByRole("button", { name: "New Theme from current" }));
  await waitFor(() => expect(themeCreateFromCurrent).toHaveBeenCalledWith("dark"));
  fireEvent.click(screen.getByRole("button", { name: "Open Themes folder" }));
  await waitFor(() => expect(themesOpenFolder).toHaveBeenCalled());
});
