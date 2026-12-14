import type { Settings_Serialize, SettingsChanges_Deserialize } from "./bindings";
import { defineResource } from "./resource";

export type Settings = Settings_Serialize;
export type SettingsChanges = SettingsChanges_Deserialize;
export type { Appearance, Density, DiffStyle, TextSize } from "./bindings";

export const settings = defineResource({
  read: (commands) => commands.settingsGet(),
  event: "settingsChanged",
  apply: (payload) => payload,
});
