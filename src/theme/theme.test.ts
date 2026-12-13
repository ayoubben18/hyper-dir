// @vitest-environment happy-dom
import { expect, test } from "vitest";
import type { Settings, Theme, ThemeColors } from "../core";
import { applyAppearance } from "./appearance";
import { applyTheme } from "./apply-theme";

const COLOR_KEYS: (keyof ThemeColors)[] = [
  "bg",
  "surface",
  "surface2",
  "surface3",
  "border",
  "borderStrong",
  "text",
  "text2",
  "text3",
  "accent",
  "accentSoft",
  "onAccent",
  "match",
  "ok",
  "warn",
  "danger",
  "p1",
  "p2",
  "p3",
  "p4",
  "p5",
];

/** A Theme whose every value names its kind and key, so a block shows which Theme it came from. */
function theme(kind: Theme["kind"], tag: string = kind): Theme {
  const colors = Object.fromEntries(COLOR_KEYS.map((key) => [key, `${tag}-${key}`]));
  return {
    id: `builtin/${kind}`,
    name: kind,
    kind,
    colors: colors as ThemeColors,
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
    revision: 1,
  };

  applyAppearance(settings);

  const root = document.documentElement;
  expect(root.getAttribute("data-theme")).toBe("dark");
  expect(root.getAttribute("data-density")).toBe("roomy");
  expect(root.getAttribute("data-size")).toBe("small");
});
