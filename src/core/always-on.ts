import { defineResource } from "./resource";

export type { AlwaysOn, HotkeyStatus, LaunchAtLoginStatus } from "./bindings";

/** Whether the Search hotkey is registered and Launch at login set, as the Settings ask. */
export const alwaysOn = defineResource({
  read: (commands) => commands.alwaysOnGet(),
  event: "alwaysOnChanged",
  apply: (payload) => payload,
});
