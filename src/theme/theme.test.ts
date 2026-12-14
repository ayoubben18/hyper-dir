// @vitest-environment happy-dom
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import type { Settings, Theme, ThemeColors } from "../core";
import { applyAppearance } from "./appearance";
import { applyTheme } from "./apply-theme";

const COLOR_KEYS = Object.keys({
  bg: true,
  surface: true,
  surface2: true,
  surface3: true,
  border: true,
  borderStrong: true,
  text: true,
  text2: true,
  text3: true,
  accent: true,
  accentSoft: true,
  onAccent: true,
  match: true,
  ok: true,
  warn: true,
  danger: true,
  p1: true,
  p2: true,
  p3: true,
  p4: true,
  p5: true,
} satisfies Record<keyof ThemeColors, true>) as (keyof ThemeColors)[];

/** A Theme whose every value names its kind and key, so a block shows which Theme it came from. */
function theme(kind: Theme["kind"], tag: string = kind): Theme {
  const colors = Object.fromEntries(COLOR_KEYS.map((key) => [key, `${tag}-${key}`])) as ThemeColors;
  return {
    id: `builtin/${kind}`,
    name: kind,
    kind,
    colors,
    fonts: { ui: `${tag} UI`, code: `${tag} Code` },
  };
}

function themeSheets() {
  return [...document.head.querySelectorAll("style")];
}

/** The declarations of the block `selector` opens, as written in the one Theme stylesheet. */
function block(css: string, selector: string): string {
  const start = css.indexOf(`${selector} {`);
  expect(start, `no ${selector} block`).toBeGreaterThanOrEqual(0);
  return css.slice(start, css.indexOf("}", start));
}

test("applyTheme writes one stylesheet with a light, a dark and a System block holding every key", () => {
  applyTheme({ light: theme("light"), dark: theme("dark") });

  const css = themeSheets()[0]?.textContent ?? "";
  const blocks = {
    light: block(css, ":root"),
    dark: block(css, ':root[data-theme="dark"]'),
    system: block(css, '@media (prefers-color-scheme: dark) { :root[data-theme="system"]'),
  };
  for (const [name, declarations] of Object.entries(blocks)) {
    const kind = name === "light" ? "light" : "dark";
    for (const key of COLOR_KEYS) expect(declarations).toContain(`: ${kind}-${key};`);
    expect(declarations).toContain(`--bg: ${kind}-bg;`);
    expect(declarations).toContain(`--font-ui: "${kind} UI"`);
    expect(declarations).toContain(`--font-code: "${kind} Code"`);
  }
});

test("applying Themes again replaces the stylesheet instead of adding one", () => {
  applyTheme({ light: theme("light"), dark: theme("dark") });
  applyTheme({ light: theme("light", "next"), dark: theme("dark") });

  const sheets = themeSheets();
  expect(sheets).toHaveLength(1);
  expect(sheets[0]?.textContent).toContain("--bg: next-bg;");
  expect(sheets[0]?.textContent).not.toContain("--bg: light-bg;");
});

test("applyAppearance maps Settings onto the root element", () => {
  const settings: Settings = {
    appearance: "dark",
    density: "roomy",
    textSize: "small",
    lightTheme: "builtin/light",
    darkTheme: "builtin/dark",
    terminalApp: "",
    diffStyle: "unified",
    searchHotkey: "Ctrl+Alt+Space",
    launchAtLogin: false,
    zoom: 100,
    revision: 1,
  };

  applyAppearance(settings);

  const root = document.documentElement;
  expect(root.getAttribute("data-theme")).toBe("dark");
  expect(root.getAttribute("data-density")).toBe("roomy");
  expect(root.getAttribute("data-size")).toBe("small");
});

test("density and text size reach the tokens every view reads: row heights, UI and code text", () => {
  const style = document.createElement("style");
  // Read from disk: Vitest's CSS handling empties a `?raw` import.
  style.textContent = readFileSync(`${import.meta.dirname}/tokens.css`, "utf8");
  document.head.append(style);
  const root = document.documentElement;
  const token = (name: string) => getComputedStyle(root).getPropertyValue(name).trim();
  const tokensAt = (attribute: string, value: string, names: string[]) => {
    root.setAttribute(attribute, value);
    return names.map(token);
  };

  const rows = ["--row-h", "--row-h-l", "--row-pad", "--code-lh"];
  const density = ["compact", "normal", "roomy"].map((d) => tokensAt("data-density", d, rows));
  const text = ["--ui-size", "--ui-size-s", "--ui-size-xs", "--ui-size-2xs", "--ui-size-3xs"];
  const sizes = [...text, "--code-size", "--prose-size"];
  const size = ["small", "medium", "large"].map((s) => tokensAt("data-size", s, sizes));
  style.remove();

  for (const scale of [density, size]) {
    const [less, regular, more] = scale.map((values) => values.map(Number.parseFloat));
    regular.forEach((value, i) => {
      expect(value, `token ${i} is set`).toBeGreaterThan(0);
      expect(less[i], `token ${i} shrinks`).toBeLessThan(value);
      expect(more[i], `token ${i} grows`).toBeGreaterThan(value);
    });
  }
});
