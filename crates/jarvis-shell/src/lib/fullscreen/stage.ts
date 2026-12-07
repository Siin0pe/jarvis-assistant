// The core's layer in the full screen (JAR-180): drawn for the mockup's
// 900 px, it shrinks on a lower window so the core ends above the chips,
// which sit 232 px above the bottom whatever the height (`Fullscreen.svelte`).
import { LAYOUT } from "./links";

/** The chips' top, from the window's bottom, in px. */
export const CHIPS_FROM_BOTTOM = 232;
/** The space kept between the core's bottom and the chips, in px. */
const GAP = 8;

/** The layer's scale for a window `height` px high: 1 at 900 px and above. */
export function stageScale(height: number): number {
  const needed = LAYOUT.coreTop + LAYOUT.coreSize + GAP;
  const room = height - CHIPS_FROM_BOTTOM;
  if (!(room > 0)) return 1;
  return Math.min(1, room / needed);
}
