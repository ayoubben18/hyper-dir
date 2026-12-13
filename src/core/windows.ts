import { defineResource } from "./resource";

export type { Opening, OpenWindow, Windows } from "./bindings";

/** The open Windows with their titles; app-wide. */
export const windows = defineResource({
  read: (commands) => commands.windowsGet(),
  event: "windowsChanged",
  apply: (payload) => payload,
});
