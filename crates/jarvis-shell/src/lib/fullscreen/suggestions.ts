// The requests the full screen offers at rest: first those of connected
// accounts, then one per plugin, each from a tool's `suggestion` (a plugin's
// manifest, or the catalogue for an account). Pure: the screen only reads the
// list it returns. Nothing here names an account, a plugin or a tool.

import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { Lang } from "../protocol/Lang";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { PluginId } from "../protocol/PluginId";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginState } from "../protocol/PluginState";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { connectionTools } from "../settings/connections";
import { localizedIn } from "../localized";
import { isUsable } from "../settings/functions";
import { level } from "../settings/tools";

/** The most suggestions shown at once. */
export const SUGGESTIONS_MAX = 3;

/** One button of the row: what it sends is its text, as typed. */
export interface Suggestion {
  /** Stable key for the list (account tool or plugin). */
  id: string;
  /** The phrase shown and sent with `turn.submit`. */
  text: string;
  /** The language the phrase is written in (WCAG 3.1.2). */
  lang: Lang;
}

/** Whether the tool's permission is not « Jamais » (`deny` wins). */
function allowed(settings: PermissionSettings, policy: ToolPolicy): boolean {
  return level(settings, policy) !== "never";
}

/** The first tool that has a phrase and is not set to « Jamais ». */
function offered(tools: readonly ToolPolicy[], settings: PermissionSettings, language: Lang | null | undefined) {
  const policy = tools.find((one) => one.suggestion != null && allowed(settings, one));
  if (policy?.suggestion == null) return null;
  const phrase = localizedIn(policy.suggestion, language);
  return phrase.text.trim() === "" ? null : { tool: policy.name, ...phrase };
}

/**
 * The suggestions to offer: none when the permissions could not be read;
 * otherwise the connected accounts first, in the order of the list, one per
 * tool, then one feasible tool per plugin in the core's order, three at most.
 */
export function suggestionsFor(
  plugins: readonly PluginInfo[],
  states: Readonly<Record<PluginId, PluginState>>,
  connections: readonly ConnectionInfo[],
  permissions: PermissionSettings | null,
  language: Lang | null | undefined,
): Suggestion[] {
  if (permissions === null) return [];
  const found: Suggestion[] = [];
  for (const info of connections) {
    const phrase = offered(connectionTools(info.state), permissions, language);
    if (phrase === null) continue;
    const id = `account:${phrase.tool}`;
    // Two accounts of one server offer the same request: once.
    if (!found.some((one) => one.id === id)) found.push({ id, text: phrase.text, lang: phrase.lang });
  }
  for (const info of plugins) {
    if (found.length >= SUGGESTIONS_MAX) break;
    const state = states[info.manifest.plugin.id] ?? info.state;
    if (!isUsable(state)) continue;
    const phrase = offered(info.manifest.engine?.tools ?? [], permissions, language);
    if (phrase === null) continue;
    found.push({ id: `plugin:${info.manifest.plugin.id}`, text: phrase.text, lang: phrase.lang });
  }
  return found.slice(0, SUGGESTIONS_MAX);
}
