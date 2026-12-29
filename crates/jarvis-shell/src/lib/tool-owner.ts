// Who runs a tool, as the user knows it: a plugin by its manifest's name, a
// linked account by its connection's, Jarvis itself for the core's own
// tools. Never a name made up here.

import { localizedIn, type LocalizedText } from "./localized";
import type { ConnectionInfo } from "./protocol/ConnectionInfo";
import type { Lang } from "./protocol/Lang";
import type { PluginId } from "./protocol/PluginId";
import type { PluginInfo } from "./protocol/PluginInfo";
import { texts } from "./texts";

/** The id the core's own tools run under (`CORE_PLUGIN` in `jarvis-protocol`). */
export const CORE_PLUGIN: PluginId = "jarvis.core";

/** What starts the id of a connection's tools, before the connection's (`CONNECTION_OWNER_PREFIX` there). */
const CONNECTION_OWNER_PREFIX = "mcp:";

/** An owner's name; `lang` is absent for a name in no language (a brand, an account). */
export type OwnerName = Pick<LocalizedText, "text"> & Partial<Pick<LocalizedText, "lang">>;

/** The name of the plugin or account `id`; `null` when the core listed none by that id. */
export function ownerName(
  id: PluginId,
  plugins: readonly PluginInfo[],
  connections: readonly ConnectionInfo[],
  language: Lang | null | undefined,
): OwnerName | null {
  if (id === CORE_PLUGIN) return { text: texts.brand.name };
  if (id.startsWith(CONNECTION_OWNER_PREFIX)) {
    const connection = id.slice(CONNECTION_OWNER_PREFIX.length);
    const found = connections.find((info) => info.connection.id === connection);
    return found === undefined ? null : { text: found.connection.name };
  }
  const plugin = plugins.find((info) => info.manifest.plugin.id === id);
  return plugin === undefined ? null : localizedIn(plugin.manifest.plugin.name, language);
}
