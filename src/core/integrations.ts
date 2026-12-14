import { defineResource } from "./resource";

export type { Integration, IntegrationStatus, Integrations } from "./bindings";

/** Whether `hd` and the Finder Quick Action are installed; replaced after each install or uninstall. */
export const integrations = defineResource({
  read: (commands) => commands.integrationsGet(),
  event: "integrationsChanged",
  apply: (payload) => payload,
});
