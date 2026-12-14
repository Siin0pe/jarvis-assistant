// What « Fonctions » shows of each plugin, read from its manifest and its
// state. Pure: the section only renders these. Nothing is written here
// about a given plugin: every line comes from `plugin.list`.

import type { CommandError } from "../protocol/CommandError";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginMeta } from "../protocol/PluginMeta";
import type { PluginPermission } from "../protocol/PluginPermission";
import type { PluginState } from "../protocol/PluginState";
import { texts } from "../texts";
import type { PluginFilter } from "../texts/plugins";
import { ONLINE } from "./rights";

/** Whether the plugin is on: running, or on its way there. */
export function isOn(state: PluginState): boolean {
  return state.status !== "disabled" && state.status !== "failed";
}

/**
 * The state the page draws while the core has not yet followed the switch:
 * a switch turned on reads « starting » until the core's first `plugin.state`,
 * one turned off reads « off ». Otherwise the core's state.
 */
export function drawnState(state: PluginState, on: boolean): PluginState {
  if (on && !isOn(state)) return { status: "starting" };
  if (!on && isOn(state)) return { status: "disabled" };
  return state;
}

/** What the page says of a plugin's state, and whether it is a problem. */
export function stateLine(state: PluginState): { text: string; problem: boolean } {
  switch (state.status) {
    case "running":
      return { text: texts.functions.on, problem: false };
    case "disabled":
      return { text: texts.functions.off, problem: false };
    case "starting":
      return { text: texts.functions.starting, problem: false };
    case "restarting":
      return { text: texts.functions.restarting, problem: false };
    case "failed":
      return { text: texts.functions.failed, problem: true };
  }
}

/** The plugins `filter` keeps, in the list's order. */
export function filtered(
  plugins: readonly PluginInfo[],
  filter: PluginFilter,
  stateOf: (info: PluginInfo) => PluginState,
): PluginInfo[] {
  if (filter === "all") return [...plugins];
  return plugins.filter((info) => isOn(stateOf(info)) === (filter === "on"));
}

/** One access the page shows: what it reaches, and how. */
export interface Access {
  right: PluginPermission;
  title: string;
  /** « Oui », « Non », or the hosts its network reaches. */
  value: string;
  granted: boolean;
  /** It leaves the computer (spec §5 principle 5): drawn amber. */
  outside: boolean;
}

/** The accesses every page shows, granted or not, as the mockup lists them. */
const ALWAYS_SHOWN: readonly PluginPermission[] = ["files", "network", "notify", "clipboard"];

/**
 * The plugin's accesses from its manifest's `permissions`: files, network,
 * notifications and clipboard always, then any other it declares. The
 * network names the hosts the manifest lists.
 */
export function accesses(meta: PluginMeta): Access[] {
  const others = meta.permissions.filter((right) => !ALWAYS_SHOWN.includes(right));
  return [...ALWAYS_SHOWN, ...others].map((right) => {
    const granted = meta.permissions.includes(right);
    const hosts = right === "network" && granted && meta.hosts.length > 0 ? meta.hosts.join(", ") : null;
    return {
      right,
      title: texts.functions.access.rights[right],
      value: hosts ?? (granted ? texts.functions.access.yes : texts.functions.access.no),
      granted,
      outside: granted && ONLINE.includes(right),
    };
  });
}

/** Why `plugin.enable` or `plugin.disable` was refused, for the user. */
export function pluginRefusal(error: CommandError): string {
  switch (error.code) {
    case "unknown_plugin":
      return texts.functions.refused.unknown;
    case "unavailable":
      return texts.functions.refused.unavailable;
    case "plugin_requirement_missing":
      return texts.functions.refused.requirementMissing;
    case "plugin_requirement_cycle":
      return texts.functions.refused.requirementCycle;
    default:
      return texts.functions.refused.other;
  }
}

/**
 * The plugins reached from `start` by `next`, directly or not, `start`
 * left out, in the list's order: what a plugin needs, or what needs it.
 */
function reached(
  start: PluginInfo,
  plugins: readonly PluginInfo[],
  next: (info: PluginInfo) => PluginInfo[],
): PluginInfo[] {
  const seen = new Set<PluginInfo>([start]);
  const queue = [start];
  for (let info = queue.shift(); info !== undefined; info = queue.shift()) {
    for (const other of next(info)) {
      if (!seen.has(other)) {
        seen.add(other);
        queue.push(other);
      }
    }
  }
  return plugins.filter((info) => info !== start && seen.has(info));
}

/** The names of the plugins `info` needs, directly or not, that are off: its switch turns them on too. */
export function alsoOn(
  info: PluginInfo,
  plugins: readonly PluginInfo[],
  isOnNow: (info: PluginInfo) => boolean,
): string[] {
  const needs = (of: PluginInfo) =>
    plugins.filter((other) => of.manifest.plugin.requires.includes(other.manifest.plugin.id));
  return reached(info, plugins, needs)
    .filter((other) => !isOnNow(other))
    .map((other) => other.manifest.plugin.name);
}

/** The names of the plugins on that need `info`, directly or not: turning it off turns them off. */
export function alsoOff(
  info: PluginInfo,
  plugins: readonly PluginInfo[],
  isOnNow: (info: PluginInfo) => boolean,
): string[] {
  const neededBy = (of: PluginInfo) =>
    plugins.filter((other) => other.manifest.plugin.requires.includes(of.manifest.plugin.id));
  return reached(info, plugins, neededBy)
    .filter((other) => isOnNow(other))
    .map((other) => other.manifest.plugin.name);
}
