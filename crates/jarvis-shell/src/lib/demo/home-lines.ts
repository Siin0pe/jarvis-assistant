// The two lines under the clock of the validated mockup's main screen, for
// the demos whose stream publishes none: the columns and the windows start
// under them. A stream's own lines stay; an empty list is filled too. Dev only.

import type { HomeEntry } from "../protocol/HomeEntry";
import type { HudStore } from "../stores/hud.svelte";

const LINES: HomeEntry[] = [
  {
    source: "jarvis.weather",
    lead: null,
    text: { en: "4 °C, cloudy", fr: "4 °C, nuageux" },
    untilMs: null,
    open: null,
  },
  {
    source: "jarvis.reminders",
    lead: { en: "10:29", fr: "10:29" },
    text: { en: "Call Alex for dinner", fr: "Appeler Alex pour le dîner" },
    untilMs: null,
    open: null,
  },
];

export function showHomeLines(store: HudStore | null | undefined): void {
  if (store != null && store.state.home.length === 0) store.state.home = [...LINES];
}
