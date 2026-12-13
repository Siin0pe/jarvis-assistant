// What « Confidentialité » reads from the core's answers. Pure: the
// section only renders these.

import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginId } from "../protocol/PluginId";
import type { PluginInfo } from "../protocol/PluginInfo";

/** The built-in web search, whose switch the section holds. */
export const WEB_SEARCH: PluginId = "jarvis.websearch";

/** The web search among `plugin.list`'s plugins; `null` when the core lists it not. */
export function webSearch(outcome: CommandOutcome): PluginInfo | null {
  if (outcome.status !== "plugins") return null;
  return outcome.plugins.find((info) => info.manifest.plugin.id === WEB_SEARCH) ?? null;
}
