// The lines under the full screen's clock (JAR-824): at most three, in the
// order the core published, without the hidden sources or the lines past
// their end. Pure: the header and its tests share it.

import type { HomeEntry } from "../../protocol/HomeEntry";
import type { PluginId } from "../../protocol/PluginId";
import type { PluginInfo } from "../../protocol/PluginInfo";

/** The most lines the full screen shows at once. */
export const HOME_LINES_MAX = 3;

/** The lines `now` shows: not hidden, not past their end, three at most. */
export function visibleLines(
  lines: readonly HomeEntry[],
  hidden: readonly PluginId[],
  now: number,
): HomeEntry[] {
  const hiddenSet = new Set(hidden);
  return lines
    .filter((line) => !hiddenSet.has(line.source) && (line.untilMs === null || line.untilMs > now))
    .slice(0, HOME_LINES_MAX);
}

/** The next time a shown line ends, or `null` when none waits on the clock. */
export function nextLineExpiry(
  now: number,
  lines: readonly HomeEntry[],
  hidden: readonly PluginId[] = [],
): number | null {
  const hiddenSet = new Set(hidden);
  let earliest: number | null = null;
  for (const line of lines) {
    if (hiddenSet.has(line.source) || line.untilMs === null || line.untilMs <= now) continue;
    if (earliest === null || line.untilMs < earliest) earliest = line.untilMs;
  }
  return earliest;
}

/** The credit link each manifest declares, by source id. */
export function creditUrls(plugins: readonly PluginInfo[]): Record<PluginId, string> {
  const urls: Record<PluginId, string> = {};
  for (const plugin of plugins) {
    const credit = plugin.manifest.home?.credit;
    if (credit !== undefined) urls[plugin.manifest.plugin.id] = credit.url;
  }
  return urls;
}
