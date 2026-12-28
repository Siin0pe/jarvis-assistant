// The full screen's bar of functions, an icon for each function on that
// declares a window, which it opens (ADR-0089). The icons come from the plugins the core lists (`plugin.list`) and follow
// `plugin.state`: none is made up here. A core that lists no plugin gives
// no bar; the settings and the history are icons in the header's corner.

import type { Send } from "../../bridge/send";
import type { PluginIcon } from "../../protocol/PluginIcon";
import { localized } from "../../localized";
import type { Lang } from "../../protocol/Lang";
import type { PluginId } from "../../protocol/PluginId";
import type { PluginInfo } from "../../protocol/PluginInfo";
import type { PluginState } from "../../protocol/PluginState";
import type { TurnView } from "../../stores/hud";

/** An icon of the bar: a function on, whose window the user can open. */
export interface FunctionEntry {
  id: PluginId;
  /** The plugin's own name, from its manifest. */
  name: string;
  /** Its icon, from its manifest. */
  icon: PluginIcon | null;
}

/** A plugin's state: the last `plugin.state`, else the one `plugin.list` gave. */
function stateOf(plugin: PluginInfo, states: Record<PluginId, PluginState>): PluginState {
  return states[plugin.manifest.plugin.id] ?? plugin.state;
}

/** Whether a plugin in this state can be used: on, starting or restarting. */
function usable(state: PluginState): boolean {
  return state.status !== "disabled" && state.status !== "failed";
}

/** The usable plugins, in the core's order, that declare a window. */
export function windowed(plugins: PluginInfo[], states: Record<PluginId, PluginState>): PluginInfo[] {
  return plugins.filter((p) => usable(stateOf(p, states)) && p.manifest.front?.window != null);
}

/**
 * The bar's icons, in the core's order: one per `windowed` plugin, so the
 * bar changes as soon as `plugin.state` does.
 */
export function functionEntries(
  plugins: PluginInfo[],
  states: Record<PluginId, PluginState>,
  language?: Lang | null,
): FunctionEntry[] {
  return windowed(plugins, states).map((p) => ({
    id: p.manifest.plugin.id,
    name: localized(p.manifest.plugin.name, language),
    icon: p.manifest.plugin.icon ?? null,
  }));
}

/**
 * The plugin in use: the one of the turn's last call, while the turn runs
 * or waits for the user; none once it ended.
 */
export function activeFunction(turn: TurnView | null): PluginId | null {
  if (turn === null || (turn.status !== "running" && turn.status !== "waiting_permission")) return null;
  for (let i = turn.steps.length - 1; i >= 0; i--) {
    const call = turn.steps[i].call;
    if (call !== null) return call.pluginId;
  }
  return null;
}

/** The ids `plugin.state` named that `plugin.list` did not give: a plugin started since. */
export function unlisted(plugins: PluginInfo[], states: Record<PluginId, PluginState>): PluginId[] {
  return Object.keys(states).filter((id) => !plugins.some((p) => p.manifest.plugin.id === id));
}

/**
 * Asks the core for its plugins. A core with no service for them refuses
 * with `unavailable`: no plugin runs, so none. Any other refusal, or a core
 * out of reach, gives `null`, unknown: the screen then shows no bar, and
 * claims nothing about what leaves the computer.
 */
export async function loadPlugins(send: Send): Promise<PluginInfo[] | null> {
  try {
    const outcome = await send({ type: "plugin.list" });
    if (outcome.status === "plugins") return outcome.plugins;
    if (outcome.status === "rejected" && outcome.error.code === "unavailable") return [];
    console.warn("plugin.list was refused", outcome);
    return null;
  } catch (e: unknown) {
    console.warn("plugin.list did not reach the core", e);
    return null;
  }
}
