// What « Fonctions » shows of each plugin, read from its manifest and its
// state. Pure: the section only renders these. Nothing is written here
// about a given plugin: every line comes from `plugin.list`.

import type { CommandError } from "../protocol/CommandError";
import { localized } from "../localized";
import type { Lang } from "../protocol/Lang";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginMeta } from "../protocol/PluginMeta";
import type { PluginPermission } from "../protocol/PluginPermission";
import type { PluginState } from "../protocol/PluginState";
import { texts } from "../texts";
import { ONLINE } from "./rights";

/** Whether the plugin is on: running, on its way there, or waiting for its settings. */
export function isOn(state: PluginState): boolean {
  return state.status !== "disabled" && state.status !== "failed";
}

/** Whether the plugin gives its tools, now or in a moment: on, with its required settings filled. */
export function isUsable(state: PluginState): boolean {
  return isOn(state) && state.status !== "needs_settings";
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
    case "needs_settings":
      return { text: texts.functions.needsSettings, problem: true };
    case "starting":
      return { text: texts.functions.starting, problem: false };
    case "restarting":
      return { text: texts.functions.restarting, problem: false };
    case "failed":
      return { text: texts.functions.failed, problem: true };
  }
}

/**
 * What a function's line reads: its number of tools, or what it does when it
 * has none; then what the switch does not say: a problem, a start under way,
 * or what turning it on turns on too.
 */
export function rowLine(
  info: PluginInfo,
  state: PluginState,
  needed: readonly string[],
  language?: Lang | null,
): { text: string; problem: boolean } {
  const tools = info.manifest.engine?.tools.length ?? 0;
  const parts = [tools > 0 ? texts.functions.tools(tools) : localized(info.manifest.plugin.description, language)];
  const line = stateLine(state);
  if (state.status !== "running" && state.status !== "disabled") parts.push(line.text);
  if (!isOn(state) && needed.length > 0) parts.push(texts.functions.alsoOn(needed));
  return { text: parts.join(" · "), problem: line.problem };
}

/** One access the page shows: what it reaches, and how. */
export interface Access {
  right: PluginPermission;
  title: string;
  /** « oui », « non », the hosts its network reaches, or « Tous les sites ». */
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
 * network names the hosts the manifest lists, or « Tous les sites » when it
 * lists none.
 */
export function accesses(meta: PluginMeta): Access[] {
  const others = meta.permissions.filter((right) => !ALWAYS_SHOWN.includes(right));
  return [...ALWAYS_SHOWN, ...others].map((right) => {
    const granted = meta.permissions.includes(right);
    let value = granted ? texts.functions.access.yes : texts.functions.access.no;
    if (right === "network" && granted) {
      value = meta.hosts.length > 0 ? meta.hosts.join(", ") : texts.functions.access.allSites;
    }
    return {
      right,
      title: texts.functions.access.rights[right],
      value,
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

/** The names of the plugins `info` needs, directly or not, that are off: its switch turns them on too. */
export function alsoOn(
  info: PluginInfo,
  plugins: readonly PluginInfo[],
  isOnNow: (info: PluginInfo) => boolean,
  language?: Lang | null,
): string[] {
  const seen = new Set<PluginInfo>([info]);
  const queue = [info];
  for (let current = queue.shift(); current !== undefined; current = queue.shift()) {
    for (const other of plugins) {
      if (current.manifest.plugin.requires.includes(other.manifest.plugin.id) && !seen.has(other)) {
        seen.add(other);
        queue.push(other);
      }
    }
  }
  return plugins
    .filter((other) => other !== info && seen.has(other) && !isOnNow(other))
    .map((other) => localized(other.manifest.plugin.name, language));
}
