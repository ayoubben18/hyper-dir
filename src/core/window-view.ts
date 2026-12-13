import type { ExpandedProject_Serialize, WindowView_Serialize } from "./bindings";
import { defineResource } from "./resource";

export type WindowView = WindowView_Serialize;
export type ExpandedProject = ExpandedProject_Serialize;

/** The calling Window's view; its event reaches only this Window. */
export const windowView = defineResource({
  read: (commands) => commands.windowViewGet(),
  event: "windowViewChanged",
  apply: (payload) => payload,
});
