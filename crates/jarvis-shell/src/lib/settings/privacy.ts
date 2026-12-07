// What « Confidentialité » says from the core's answers (JAR-155). Pure: the
// section only renders these. Only what the core answers is shown as a
// fact of this computer; the rest is the spec's (§5 principle 5, §6.6).

import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginPermission } from "../protocol/PluginPermission";
import { texts } from "../texts";

/** The line of « Ce qui sort » on the model. */
export interface ModelLine {
  text: string;
  /** The model is not on this computer: the requests go to it. */
  remote: boolean;
}

/** Where the active profile's model runs, from `profile.list`. */
export function modelLine(outcome: CommandOutcome): ModelLine {
  const unknown = { text: texts.privacy.modelUnknown, remote: false };
  if (outcome.status !== "profiles") return unknown;
  const active = outcome.profiles.find((profile) => profile.name === outcome.active);
  if (active === undefined) return unknown;
  const address = active.baseUrl.replace(/^https?:\/\//, "").replace(/\/$/, "");
  return active.local
    ? { text: texts.privacy.modelLocal(address), remote: false }
    : { text: texts.privacy.modelRemote(address), remote: true };
}

/**
 * The rights that reach the internet: `network`, and mail and the agenda,
 * which spec §5 (principle 5) counts as going online whatever their
 * manifest's other rights.
 */
const ONLINE: readonly PluginPermission[] = ["network", "mail", "agenda"];

/** One plugin and whether it reaches the internet. */
export interface PluginLine {
  /** The plugin's id, unique where its name may not be. */
  id: string;
  name: string;
  network: boolean;
  text: string;
}

/**
 * Each plugin and whether it may go online: its manifest's rights (the
 * « Accès » column of spec §6.4), `network`, `mail` or `agenda`. `null`
 * while the core does not list the plugins (`plugin.list` answered
 * otherwise).
 */
export function pluginLines(outcome: CommandOutcome): PluginLine[] | null {
  if (outcome.status !== "plugins") return null;
  return outcome.plugins.map((info: PluginInfo) => {
    const network = info.manifest.plugin.permissions.some((right) => ONLINE.includes(right));
    return {
      id: info.manifest.plugin.id,
      name: info.manifest.plugin.name,
      network,
      text: network ? texts.privacy.pluginNetwork : texts.privacy.pluginLocal,
    };
  });
}
