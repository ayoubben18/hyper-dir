import type { ThemeEntry_Serialize, Themes_Serialize } from "./bindings";
import { defineResource } from "./resource";

export type Themes = Themes_Serialize;
export type ThemeEntry = ThemeEntry_Serialize;
export type { Theme, ThemeColors, ThemeKind, ThemeStatus } from "./bindings";

export const themes = defineResource({
  read: (commands) => commands.themesGet(),
  event: "themesChanged",
  apply: (payload) => payload,
});
