import type {
  ExpandedProject_Serialize,
  GitPanel_Serialize,
  OpenTarget_Deserialize,
  Split_Serialize,
  WindowView_Serialize,
} from "./bindings";
import { defineResource } from "./resource";

export type WindowView = WindowView_Serialize;
export type ExpandedProject = ExpandedProject_Serialize;
export type Split = Split_Serialize;
export type GitPanel = GitPanel_Serialize;
export type OpenTarget = OpenTarget_Deserialize;
export type {
  AddRequest,
  Hideable,
  MenuAction,
  MenuRequest,
  Place,
  ShownProject,
  SplitMode,
  SplitView,
  Tab,
  TabFile,
} from "./bindings";
export { MOST_SPLITS } from "./bindings";

/** The calling Window's view; its event reaches only this Window. */
export const windowView = defineResource({
  read: (commands) => commands.windowViewGet(),
  event: "windowViewChanged",
  apply: (payload) => payload,
});
