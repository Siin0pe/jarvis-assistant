// The rights that reach the internet (spec §5, principle 5), read by
// « Fonctions ».

import type { PluginPermission } from "../protocol/PluginPermission";

/** The rights that reach the internet: `network` alone. */
export const ONLINE: readonly PluginPermission[] = ["network"];

/** Whether a plugin with these rights may send something off this computer. */
export function goesOnline(permissions: readonly PluginPermission[]): boolean {
  return permissions.some((right) => ONLINE.includes(right));
}
