// What the « Fonctions » section shows of each plugin, read from its manifest
// and its state (JAR-154). Pure: the section only renders these. Nothing is
// written here about a given plugin: every line comes from `plugin.list`.

import type { CommandError } from "../protocol/CommandError";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginMeta } from "../protocol/PluginMeta";
import type { PluginState } from "../protocol/PluginState";
import { texts } from "../texts";
import { ONLINE, goesOnline } from "./rights";

/** Where a plugin's work goes, as its manifest declares it (EF-11). */
export interface Reach {
  /** The line under the description; none for a plugin that reaches nothing here. */
  text: string | null;
  /** `true` when it leaves the computer: the line is amber. */
  outside: boolean;
}

/**
 * « Se connecte à api.search.brave.com » for a plugin with a right that
 * reaches the internet (`network`, `mail` or `agenda`, spec §5 principle 5),
 * its hosts named when the manifest lists them; otherwise « Reste sur cet
 * ordinateur »: only what it reaches there, or nothing (JAR-333).
 */
export function reach(meta: PluginMeta): Reach {
  const local = meta.permissions.filter((p) => !ONLINE.includes(p)).map((p) => texts.functions.rights[p]);
  if (goesOnline(meta.permissions)) {
    const hosts = meta.hosts.length > 0 ? meta.hosts.join(", ") : texts.functions.anyHost;
    return { text: texts.functions.connects(hosts, local), outside: true };
  }
  return { text: texts.functions.reaches(local), outside: false };
}

/** Whether the plugin is on: running, or on its way there. */
export function isOn(state: PluginState): boolean {
  return state.status !== "disabled" && state.status !== "failed";
}

/** What the row says of a plugin's state, when it is not simply on or off. */
export function stateLine(state: PluginState): { text: string; problem: boolean } | null {
  switch (state.status) {
    case "running":
    case "disabled":
      return null;
    case "starting":
      return { text: texts.functions.starting, problem: false };
    case "restarting":
      return { text: texts.functions.restarting(state.attempt), problem: false };
    case "failed":
      return { text: texts.functions.failed(state.reason), problem: true };
  }
}

/** One row of the section. */
export interface PluginRow {
  id: string;
  title: string;
  description: string;
  reach: Reach;
}

export function pluginRow(info: PluginInfo): PluginRow {
  const meta = info.manifest.plugin;
  return { id: meta.id, title: meta.name, description: meta.description, reach: reach(meta) };
}

/** Why `plugin.enable` or `plugin.disable` was refused, for the user. */
export function pluginRefusal(error: CommandError): string {
  switch (error.code) {
    case "unknown_plugin":
      return texts.functions.refused.unknown;
    case "unavailable":
      return texts.functions.refused.unavailable;
    default:
      return texts.functions.refused.other(error.code);
  }
}
