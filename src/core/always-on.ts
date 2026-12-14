import { defineResource } from "./resource";

export type { AlwaysOn, HotkeyStatus, LoginItemStatus } from "./bindings";

/** Whether the Search hotkey is registered and the login item set, as the Settings ask. */
export const alwaysOn = defineResource({
  read: (commands) => commands.alwaysOnGet(),
  event: "alwaysOnChanged",
  apply: (payload) => payload,
});
