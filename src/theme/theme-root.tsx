import { type ReactNode, useLayoutEffect } from "react";
import { settings, themes, useResource } from "../core";
import { applyAppearance } from "./appearance";
import { applyTheme } from "./apply-theme";
import "@fontsource/geist-sans/400.css";
import "@fontsource/geist-sans/500.css";
import "@fontsource/geist-sans/600.css";
import "@fontsource/geist-mono/400.css";
import "@fontsource/geist-mono/500.css";
import "./tokens.css";

/** Keeps the Theme stylesheet and the root's Appearance in step with the core; renders once both are known. */
export function ThemeRoot({ children }: { children: ReactNode }) {
  const themesState = useResource(themes);
  const settingsState = useResource(settings);

  useLayoutEffect(() => {
    if (themesState.status === "ready") applyTheme(themesState.data);
  }, [themesState]);
  useLayoutEffect(() => {
    if (settingsState.status === "ready") applyAppearance(settingsState.data);
  }, [settingsState]);

  if (themesState.status === "loading" || settingsState.status === "loading") return null;
  return children;
}
