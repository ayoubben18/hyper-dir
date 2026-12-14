import type { DiffStyle } from "../../core";

export const DIFF_STYLES: [DiffStyle, string][] = [
  ["unified", "Unified"],
  ["sideBySide", "Side by side"],
];

/** Narrower than this, a Split shows side by side as unified. */
export const SIDE_BY_SIDE_MIN = 620;
