import type { Theme, ThemeColors } from "../core";

const COLOR_PROPERTIES: Record<keyof ThemeColors, string> = {
  bg: "--bg",
  surface: "--surface",
  surface2: "--surface-2",
  surface3: "--surface-3",
  border: "--border",
  borderStrong: "--border-strong",
  text: "--text",
  text2: "--text-2",
  text3: "--text-3",
  accent: "--accent",
  accentSoft: "--accent-soft",
  onAccent: "--on-accent",
  match: "--match",
  ok: "--ok",
  warn: "--warn",
  danger: "--danger",
  p1: "--p1",
  p2: "--p2",
  p3: "--p3",
  p4: "--p4",
  p5: "--p5",
};

const UI_FALLBACK = '"Geist Sans", -apple-system, BlinkMacSystemFont, sans-serif';
const CODE_FALLBACK = '"Geist Mono", ui-monospace, "SF Mono", Menlo, monospace';

let sheet: HTMLStyleElement | undefined;

/** Writes the one Theme stylesheet: light by default, dark, and dark under System when macOS is dark. */
export function applyTheme({ light, dark }: { light: Theme; dark: Theme }) {
  if (!sheet) {
    sheet = document.createElement("style");
    document.head.append(sheet);
  }
  sheet.textContent = `:root { ${declarations(light)} }
:root[data-theme="dark"] { ${declarations(dark)} }
@media (prefers-color-scheme: dark) { :root[data-theme="system"] { ${declarations(dark)} } }`;
}

function declarations(theme: Theme): string {
  const colors = Object.entries(COLOR_PROPERTIES).map(
    ([key, property]) => `${property}: ${theme.colors[key as keyof ThemeColors]};`,
  );
  return [
    `color-scheme: ${theme.kind};`,
    ...colors,
    `--font-ui: ${fontFamily(theme.fonts.ui)}, ${UI_FALLBACK};`,
    `--font-code: ${fontFamily(theme.fonts.code)}, ${CODE_FALLBACK};`,
  ].join(" ");
}

/** The Mac's own fonts, which a stylesheet names bare (the catalog lowercases them). */
const SYSTEM_FONTS = new Set([
  "system-ui",
  "ui-sans-serif",
  "ui-serif",
  "ui-monospace",
  "ui-rounded",
]);

function fontFamily(family: string): string {
  if (SYSTEM_FONTS.has(family)) return family;
  return `"${family.replace(/["\\]/g, "\\$&")}"`;
}
