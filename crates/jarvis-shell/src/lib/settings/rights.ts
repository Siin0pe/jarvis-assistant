// The rights that reach the internet (spec §5, principle 5), read by
// « Fonctions ». Mail and the agenda go through internet whatever their
// manifest's other rights.

import type { PluginPermission } from "../protocol/PluginPermission";

/** The rights that reach the internet: `network`, and mail and the agenda. */
export const ONLINE: readonly PluginPermission[] = ["network", "mail", "agenda"];

/** Whether a plugin with these rights may send something off this computer. */
export function goesOnline(permissions: readonly PluginPermission[]): boolean {
  return permissions.some((right) => ONLINE.includes(right));
}
