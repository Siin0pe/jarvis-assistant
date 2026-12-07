// What « Confidentialité » says from the core's answers (JAR-155). Pure: the
// section only renders these. Only what the core answers is shown as a
// fact of this computer; the rest is the spec's (§5 principle 5, §6.6).

import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginInfo } from "../protocol/PluginInfo";
import { texts } from "../texts";

/** Where the active profile's model runs, from `profile.list`. */
export function modelLine(outcome: CommandOutcome): string {
  if (outcome.status !== "profiles") return texts.privacy.modelUnknown;
  const active = outcome.profiles.find((profile) => profile.name === outcome.active);
  if (active === undefined) return texts.privacy.modelUnknown;
  const address = active.baseUrl.replace(/^https?:\/\//, "").replace(/\/$/, "");
  return active.local ? texts.privacy.modelLocal(address) : texts.privacy.modelRemote(address);
}

/** One plugin and whether it reaches the internet. */
export interface PluginLine {
  name: string;
  network: boolean;
  text: string;
}

/**
 * Each plugin and whether it may go online: its manifest's `network` right
 * (the « Accès » column of spec §6.4). `null` while the core does not list
 * the plugins (`plugin.list` answered otherwise).
 */
export function pluginLines(outcome: CommandOutcome): PluginLine[] | null {
  if (outcome.status !== "plugins") return null;
  return outcome.plugins.map((info: PluginInfo) => {
    const network = info.manifest.plugin.permissions.includes("network");
    return {
      name: info.manifest.plugin.name,
      network,
      text: network ? texts.privacy.pluginNetwork : texts.privacy.pluginLocal,
    };
  });
}
