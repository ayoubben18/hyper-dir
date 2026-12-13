import type { Settings } from "../core";

/** Maps Settings onto the root element, where the Theme stylesheet and tokens.css read them. */
export function applyAppearance(settings: Settings) {
  const root = document.documentElement.dataset;
  root.theme = settings.appearance;
  root.density = settings.density;
  root.size = settings.textSize;
}
