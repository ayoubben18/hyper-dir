import { useSyncExternalStore } from "react";
import { settings, type Theme, themes, useResource } from "../core";

const DARK = "(prefers-color-scheme: dark)";

function subscribe(changed: () => void) {
  const query = window.matchMedia(DARK);
  query.addEventListener("change", changed);
  return () => query.removeEventListener("change", changed);
}

const macDark = () => window.matchMedia(DARK).matches;

/**
 * The Theme on screen now (under System, the one macOS is showing), or null until known.
 * Only for a renderer that takes colour values rather than reading the CSS properties.
 */
export function useShownTheme(): Theme | null {
  const themesState = useResource(themes);
  const settingsState = useResource(settings);
  const dark = useSyncExternalStore(subscribe, macDark);
  if (themesState.status !== "ready" || settingsState.status !== "ready") return null;
  const appearance = settingsState.data.appearance;
  const kind = appearance === "system" ? (dark ? "dark" : "light") : appearance;
  return themesState.data[kind];
}
