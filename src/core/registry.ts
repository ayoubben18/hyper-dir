import type {
  Candidate_Serialize,
  Destination_Deserialize,
  Group,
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

/** One entry of the top level: an ungrouped Project, or a Group with its Projects in order. */
export type TopLevelItem =
  | { kind: "project"; project: Project }
  | { kind: "group"; group: Group; projects: Project[] };

/**
 * `projects` (in Registry order, any subset of it) as the top level shows them: a Group
 * stands where its first Project is, holding the ones that follow it.
 */
export function topLevel(projects: Project[], groups: Group[]): TopLevelItem[] {
  const byId = new Map(groups.map((group) => [group.id, group]));
  const items: TopLevelItem[] = [];
  const started = new Map<number, Project[]>();
  for (const project of projects) {
    const group = project.group === null ? undefined : byId.get(project.group);
    if (!group) {
      items.push({ kind: "project", project });
      continue;
    }
    const held = started.get(group.id);
    if (held) {
      held.push(project);
      continue;
    }
    const opened = [project];
    started.set(group.id, opened);
    items.push({ kind: "group", group, projects: opened });
  }
  return items;
}
