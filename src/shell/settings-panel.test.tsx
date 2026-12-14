// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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
  searchHotkey: "Ctrl+Alt+Space",
  launchAtLogin: false,
  zoom: 100,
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

test("Command line and Finder shows each integration's status, and a cancelled install shows under its row", async () => {
  const integrationsInstall = vi.fn();
  const core = fakeCore({
    settingsGet: () => chosen,
    themesGet: () => listed,
    integrationsGet: () => ({
      revision: 1,
      hd: { kind: "notInstalled" },
      quickAction: {
        kind: "elsewhere",
        target: "/Users/me/Library/Services/Open in hyper-dir.workflow",
      },
    }),
    integrationsInstall,
  });
  renderPanel(core);

  const section = await screen.findByRole("region", { name: "Command line and Finder" });
  const row = (label: string) =>
    within(section).getByText(label).closest(".set-row") as HTMLElement;
  await waitFor(() => expect(within(row("command")).getByText("Not installed")).toBeTruthy());
  const quickAction = row("Finder Quick Action");
  expect(
    within(quickAction).getByText(
      "another workflow has its name: /Users/me/Library/Services/Open in hyper-dir.workflow",
    ),
  ).toBeTruthy();
  expect(within(quickAction).getByRole("button", { name: "Install" })).toHaveProperty(
    "disabled",
    true,
  );

  core.fail("integrationsInstall", {
    kind: "promptCancelled",
    message: "The admin prompt was cancelled",
  });
  fireEvent.click(within(row("command")).getByRole("button", { name: "Install" }));
  await waitFor(() => expect(within(row("command")).getByText("Cancelled.")).toBeTruthy());
  expect(within(quickAction).queryByText("Cancelled.")).toBeNull();

  core.fail("integrationsInstall", null);
  integrationsInstall.mockReturnValue({
    revision: 2,
    hd: { kind: "installed" },
    quickAction: { kind: "notInstalled" },
  });
  fireEvent.click(within(row("command")).getByRole("button", { name: "Install" }));
  await waitFor(() => expect(integrationsInstall).toHaveBeenCalledWith("hd"));
  act(() =>
    core.emit("integrationsChanged", {
      revision: 2,
      hd: { kind: "installed" },
      quickAction: { kind: "notInstalled" },
    }),
  );
  await waitFor(() => expect(within(row("command")).getByText("Installed")).toBeTruthy());
  expect(within(row("command")).getByRole("button", { name: "Uninstall" })).toBeTruthy();
});

test("Always on shows a refused hotkey and a failed Launch at login, and Clear and the switch save the change", async () => {
  const settingsUpdate = vi.fn(() => chosen);
  renderPanel(
    fakeCore({
      settingsGet: () => chosen,
      themesGet: () => listed,
      alwaysOnGet: () => ({
        revision: 1,
        hotkey: { kind: "refused" },
        launchAtLogin: { kind: "failed", message: "Operation not permitted" },
      }),
      settingsUpdate,
    }),
  );

  const section = await screen.findByRole("region", { name: "Always on" });
  await waitFor(() => expect(within(section).getByText("In use by another app")).toBeTruthy());
  expect(within(section).getByText("Operation not permitted")).toBeTruthy();
  expect(within(section).getByRole("button", { name: "⌃⌥Space" })).toBeTruthy();

  fireEvent.click(within(section).getByRole("button", { name: "Clear" }));
  await waitFor(() => expect(settingsUpdate).toHaveBeenCalledWith({ searchHotkey: null }));
  fireEvent.click(within(section).getByRole("switch", { name: /^Launch at login/ }));
  await waitFor(() => expect(settingsUpdate).toHaveBeenCalledWith({ launchAtLogin: true }));
});
