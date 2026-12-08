// The core's layer in the full screen (JAR-180): drawn for the mockup's
// 900 px, it shrinks on a lower window so the core ends above the chips,
// which sit `CHIPS_FROM_BOTTOM` above the bottom whatever the height
// (`Fullscreen.svelte`). On a higher window it moves down instead, so the
// core sits in the middle of the room between the header and the chips
// (JAR-221).
import { LAYOUT } from "./links";

/**
 * The chips' top, from the window's bottom, in px: the chips (36), the
 * request (one line of 17 px), the answer's three lines of 25 px, the gaps
 * between them (12 each), and 12 px above the footer's two lines of
 * telemetry (60 px from the bottom). The answer's box is `Answer.svelte`'s.
 */
export const CHIPS_FROM_BOTTOM = 264;
/** The space kept between the core's bottom and the chips, in px. */
const GAP = 8;

/** The height the core's layer needs at the mockup's size: its top margin, the core, the gap. */
const NEEDED = LAYOUT.coreTop + LAYOUT.coreSize + GAP;

/** The room above the chips on a window `height` px high, or `null` before it has a height. */
function room(height: number): number | null {
  const above = height - CHIPS_FROM_BOTTOM;
  return above > 0 ? above : null;
}

/** The layer's scale for a window `height` px high: 1 once the core fits above the chips. */
export function stageScale(height: number): number {
  const above = room(height);
  if (above === null) return 1;
  return Math.min(1, above / NEEDED);
}

/**
 * How far down the layer moves on a window `height` px high, in px: half
 * the room the core does not need, so it sits as far from the header as
 * from the chips; 0 on a window where it shrinks.
 */
export function stageOffset(height: number): number {
  const above = room(height);
  if (above === null) return 0;
  return Math.max(0, (above - NEEDED) / 2);
}
