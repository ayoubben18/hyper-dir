import { defineResource } from "./resource";

export type { Theme, ThemeColors, ThemeEntry, ThemeKind, Themes } from "./bindings";

export const themes = defineResource({
  read: (commands) => commands.themesGet(),
  event: "themesChanged",
  apply: (payload) => payload,
});
