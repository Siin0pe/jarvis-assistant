// The sources of the lines under the clock (« Affichage », « Lignes sous
// l'heure »): the functions whose manifest declares one, pushed or read, and
// the connections whose connector declares one. Pure: the section only renders
// these.

import { localized } from "../localized";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { Lang } from "../protocol/Lang";
import type { PluginId } from "../protocol/PluginId";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginState } from "../protocol/PluginState";
import { isUsable } from "./functions";

/** One source of a line under the clock, with the name the user knows. */
export interface HomeLineSource {
  id: PluginId;
  name: string;
  /** Its function is off or failed: its line can be kept hidden meanwhile. */
  disabled: boolean;
}

/** The sources in the order of the settings: the functions, then the connections. */
export function homeLineSources(
  plugins: readonly PluginInfo[],
  connections: readonly ConnectionInfo[],
  states: Readonly<Record<PluginId, PluginState>>,
  language: Lang,
): HomeLineSource[] {
  const functions = plugins
    .filter(
      (plugin) =>
        plugin.manifest.home?.line === true || plugin.manifest.home?.read !== undefined,
    )
    .map((plugin) => {
      const id = plugin.manifest.plugin.id;
      const state = states[id] ?? plugin.state;
      return {
        id,
        name: localized(plugin.manifest.plugin.name, language),
        disabled: !isUsable(state),
      };
    });
  const linked = connections.flatMap((info) =>
    info.home === undefined
      ? []
      : [{ id: info.home, name: info.connection.name, disabled: false }],
  );
  return [...functions, ...linked];
}

/** The hidden sources after showing or hiding `source`. */
export function withLineShown(
  hidden: readonly PluginId[],
  source: PluginId,
  shown: boolean,
): PluginId[] {
  if (shown) return hidden.filter((id) => id !== source);
  return hidden.includes(source) ? [...hidden] : [...hidden, source];
}
