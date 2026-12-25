// The core's layer in the full screen: drawn for the mockup's
// 900 px, it shrinks on a lower window so the core ends above the chips,
// which sit `CHIPS_FROM_BOTTOM` above the bottom whatever the height
// (`Fullscreen.svelte`). On a higher window it moves down instead, so the
// core sits in the middle of the room between the header and the chips.
// The bottom keeps room for a long request and a long answer,
// each in its own box, so the core moves up a little to leave it.
import { ANSWER_LINES, REQUEST_LINES } from "./answer/size";
import { LAYOUT } from "./links";

/** The parts of the full screen's bottom, in px, from the chips down to the window's bottom. */
export const BOTTOM = {
  /** The function chips' height. */
  chips: 36,
  /** The gap between the chips, the request and the answer (`--space-12`). */
  gap: 12,
  /** The request's box: `REQUEST_LINES` lines of 17 px (`--text-section`) at a leading of 1.5. */
  request: REQUEST_LINES * 17 * 1.5,
  /** The answer's box: `ANSWER_LINES` lines of 25 px (`--text-answer`) at a leading of 1.4. */
  answer: ANSWER_LINES * 25 * 1.4,
  /** The footer's two lines of telemetry (60 px from the bottom), and 12 px above them. */
  footer: 60 + 12,
} as const;

/**
 * The chips' top, from the window's bottom, in px: the chips, the request's
 * box and the answer's, each scrolling past its height, the gaps
 * between them, and the footer. The boxes are `Answer.svelte`'s.
 */
export const CHIPS_FROM_BOTTOM = Math.ceil(
  BOTTOM.chips + BOTTOM.gap + BOTTOM.request + BOTTOM.gap + BOTTOM.answer + BOTTOM.footer,
);
/** The space kept between the core's bottom and the chips, in px. */
const GAP = 8;

/**
 * The highest screen y (in px) where Sources and Activity may start: 8 px
 * below the clock column's 173 px reserved height, and below the right
 * corner's actions and model state.
 */
export const PANEL_MIN_TOP = 181;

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

/**
 * The panels' top, in the layer's px: `LAYOUT.panelTop`, or lower when
 * scaling the layer would lift them above `PANEL_MIN_TOP` on screen.
 */
export function panelTop(height: number): number {
  const scale = stageScale(height);
  const offset = stageOffset(height);
  return Math.max(LAYOUT.panelTop, (PANEL_MIN_TOP - offset) / scale);
}

/**
 * The panels' maximum height, in the layer's px, so they stay above the
 * request and scroll on a short window; `null` before the window has a height.
 */
export function panelMaxHeight(height: number): number | null {
  const above = room(height);
  if (above === null) return null;
  const scale = stageScale(height);
  const offset = stageOffset(height);
  return Math.max(0, (above - offset) / scale - panelTop(height));
}
