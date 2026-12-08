// The full screen's function chips and what its tagline says (JAR-145).
// The chips come from the plugins the core lists (`plugin.list`, JAR-7):
// none is made up here. A core that lists no plugin gives no chip; the
// settings and the history are icons in the header's corner (JAR-194).

import type { Send } from "../../bridge/send";
import type { PluginId } from "../../protocol/PluginId";
import type { PluginInfo } from "../../protocol/PluginInfo";
import type { PluginState } from "../../protocol/PluginState";
import type { TurnView } from "../../stores/hud";

/** A chip: a plugin the user can open from the full screen. */
export interface FunctionChip {
  id: PluginId;
  /** The plugin's own name, from its manifest. */
  name: string;
}

/** A plugin's state: the last `plugin.state`, else the one `plugin.list` gave. */
function stateOf(plugin: PluginInfo, states: Record<PluginId, PluginState>): PluginState {
  return states[plugin.manifest.plugin.id] ?? plugin.state;
}

/** Whether a plugin in this state can be used: on, starting or restarting. */
function usable(state: PluginState): boolean {
  return state.status !== "disabled" && state.status !== "failed";
}

/**
 * The chips, in the core's order: each usable plugin with something to show
 * in the HUD (a widget). A plugin with no widget works through the voice
 * alone and gets no chip.
 */
export function functionChips(plugins: PluginInfo[], states: Record<PluginId, PluginState>): FunctionChip[] {
  return plugins
    .filter((p) => usable(stateOf(p, states)) && (p.manifest.front?.widgets.length ?? 0) > 0)
    .map((p) => ({ id: p.manifest.plugin.id, name: p.manifest.plugin.name }));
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
 * The names of the usable plugins allowed to reach the Internet: what may
 * leave the computer. The tagline names them, so « rien ne quitte cet
 * ordinateur » is said only when it is true. `null` when Jarvis cannot tell:
 * the list is unknown (`plugins` is `null`), or a plugin it does not list
 * runs. A security claim fails closed on what it did not see.
 */
export function reachingOut(plugins: PluginInfo[] | null, states: Record<PluginId, PluginState>): string[] | null {
  if (plugins === null) return null;
  if (unlisted(plugins, states).some((id) => usable(states[id]))) return null;
  return plugins
    .filter((p) => usable(stateOf(p, states)) && p.manifest.plugin.permissions.includes("network"))
    .map((p) => p.manifest.plugin.name);
}

/**
 * Asks the core for its plugins. A core with no plugin host yet refuses
 * with `unavailable`: no plugin runs, so none. Any other refusal, or a core
 * out of reach, gives `null`, unknown: the screen then shows no function
 * chip, and claims nothing about what leaves the computer.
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
