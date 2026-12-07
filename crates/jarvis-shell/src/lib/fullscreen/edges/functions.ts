// The full screen's function chips and what its tagline says (JAR-145).
// The chips come from the plugins the core lists (`plugin.list`, JAR-7):
// none is made up here. Until the core lists plugins, the screen shows
// « Réglages » alone.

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

/**
 * The names of the usable plugins allowed to reach the Internet: what may
 * leave the computer. The tagline names them, so « rien ne quitte cet
 * ordinateur » is said only when it is true.
 */
export function reachingOut(plugins: PluginInfo[], states: Record<PluginId, PluginState>): string[] {
  return plugins
    .filter((p) => usable(stateOf(p, states)) && p.manifest.plugin.permissions.includes("network"))
    .map((p) => p.manifest.plugin.name);
}

/**
 * Asks the core for its plugins. A refusal (a core with no plugin host yet)
 * or a failure to reach it gives none: the screen then shows no function
 * but « Réglages ».
 */
export async function loadPlugins(send: Send): Promise<PluginInfo[]> {
  try {
    const outcome = await send({ type: "plugin.list" });
    return outcome.status === "plugins" ? outcome.plugins : [];
  } catch (e: unknown) {
    console.warn("plugin.list did not reach the core", e);
    return [];
  }
}
