import type { Candidate_Serialize, Registry_Serialize } from "./bindings";
import { defineResource } from "./resource";

export type Registry = Registry_Serialize;
export type Candidate = Candidate_Serialize;
export type { Head, Project, ResolvedFrom, Worktree } from "./bindings";

export const registry = defineResource({
  read: (commands) => commands.registryGet(),
  event: "registryChanged",
  apply: (payload) => payload,
});
