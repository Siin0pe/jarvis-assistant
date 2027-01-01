// What stays on screen when the system says there is no internet
// (`telemetry.tick`, `online`): what a manifest or a connection declares as
// reaching it is left out. Nothing here names a plugin or a service.

import type { ConnectionInfo } from "./protocol/ConnectionInfo";
import type { HomeEntry } from "./protocol/HomeEntry";
import type { PluginInfo } from "./protocol/PluginInfo";
import { isOnThisComputer } from "./settings/connections";
import { goesOnline } from "./settings/rights";
import type { HudState } from "./stores/hud";

/** Only a « no » from the system: an unknown network is not offline. */
export function isOffline(state: Pick<HudState, "telemetry"> | null): boolean {
  return state?.telemetry?.online === false;
}

function needsInternet(info: PluginInfo): boolean {
  return goesOnline(info.manifest.plugin.permissions);
}

/** The plugins that can still answer. */
export function offlinePlugins(plugins: readonly PluginInfo[]): PluginInfo[] {
  return plugins.filter((info) => !needsInternet(info));
}

/** The connections that can still answer: the servers on this computer. */
export function offlineConnections(connections: readonly ConnectionInfo[]): ConnectionInfo[] {
  return connections.filter((info) => isOnThisComputer(info.connection));
}

/** The lines under the clock that hold nothing from the internet. */
export function offlineLines(
  lines: readonly HomeEntry[],
  plugins: readonly PluginInfo[],
  connections: readonly ConnectionInfo[],
): HomeEntry[] {
  const online = new Set([
    ...plugins.filter(needsInternet).map((info) => info.manifest.plugin.id),
    ...connections.filter((info) => !isOnThisComputer(info.connection)).map((info) => info.home),
  ]);
  return lines.filter((line) => !online.has(line.source));
}
