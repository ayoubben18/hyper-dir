import type {
  Candidate_Serialize,
  Destination_Deserialize,
  Project_Serialize,
  Registry_Serialize,
} from "./bindings";
import { defineResource } from "./resource";

export type Registry = Registry_Serialize;
export type Project = Project_Serialize;
export type Candidate = Candidate_Serialize;
export type Destination = Destination_Deserialize;
export type { Group, Head, ResolvedFrom, TopLevelEntry, Worktree } from "./bindings";

export const registry = defineResource({
  read: (commands) => commands.registryGet(),
  event: "registryChanged",
  apply: (payload) => payload,
});
