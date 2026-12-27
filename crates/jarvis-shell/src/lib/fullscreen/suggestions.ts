// The requests the full screen offers at rest: first those of connected
// accounts (`list_events`, `search_threads`), then one per plugin from its
// manifest's tool `suggestion`. Pure: the screen only reads the list it
// returns. Nothing here names a plugin: every phrase comes from a manifest
// or from `texts`.

import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { Lang } from "../protocol/Lang";
import type { Localized } from "../protocol/Localized";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { PluginId } from "../protocol/PluginId";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { PluginState } from "../protocol/PluginState";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { connectionTools } from "../settings/connections";
import { isOn } from "../settings/functions";
import { level } from "../settings/tools";
import { texts } from "../texts";

/** The most suggestions shown at once. */
export const SUGGESTIONS_MAX = 3;

/** One button of the row: what it sends is its text, as typed. */
export interface Suggestion {
  /** Stable key for the list (account or plugin). */
  id: string;
  /** The phrase shown and sent with `turn.submit`. */
  text: string;
}

/** The tool an account suggestion asks for, and the phrase in each language. */
const ACCOUNT_TOOLS = ["list_events", "search_threads"] as const;
type AccountTool = (typeof ACCOUNT_TOOLS)[number];

const ACCOUNT_PHRASES: Record<AccountTool, Localized> = {
  list_events: texts.suggestions.accounts.list_events,
  search_threads: texts.suggestions.accounts.search_threads,
};

/** The phrase in the settings' language, English by default as a tool label. */
function inLanguage(phrase: Localized, language: Lang | null | undefined): string {
  return language === "fr" ? phrase.fr : phrase.en;
}

/** Whether the tool's permission is not « Jamais » (`deny` wins). */
function allowed(settings: PermissionSettings, policy: ToolPolicy): boolean {
  return level(settings, policy) !== "never";
}

/**
 * The suggestions to offer: none when the permissions could not be read;
 * otherwise the connected accounts first, then one feasible tool per plugin
 * in the core's order, three at most.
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
  for (const tool of ACCOUNT_TOOLS) {
    const present = connections.some((info) => {
      if (info.state.status !== "connected") return false;
      const policy = connectionTools(info.state).find((one) => one.name === tool);
      return policy !== undefined && allowed(permissions, policy);
    });
    if (present) {
      found.push({ id: `account:${tool}`, text: inLanguage(ACCOUNT_PHRASES[tool], language) });
    }
  }
  for (const info of plugins) {
    if (found.length >= SUGGESTIONS_MAX) break;
    const state = states[info.manifest.plugin.id] ?? info.state;
    if (!isOn(state)) continue;
    const tools = info.manifest.engine?.tools ?? [];
    const policy = tools.find((one) => one.suggestion != null && allowed(permissions, one));
    if (policy?.suggestion == null) continue;
    const text = inLanguage(policy.suggestion, language);
    if (text.trim() === "") continue;
    found.push({ id: `plugin:${info.manifest.plugin.id}`, text });
  }
  return found.slice(0, SUGGESTIONS_MAX);
}
