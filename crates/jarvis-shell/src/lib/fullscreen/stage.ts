// The core's layer in the full screen: drawn for the mockup's
// 900 px, it shrinks on a lower window so the core ends above the chips,
// which sit `chipsFromBottom` above the bottom
// (`Fullscreen.svelte`). On a higher window it moves down instead, so the
// core sits in the middle of the room between the header and the chips.
// The bottom keeps room for a long request and a long answer,
// each in its own box, so the core moves up a little to leave it.
import { sized } from "../design/scale";
import { REQUEST_LINES, answerLines } from "./answer/size";
import { RINGS_RADIUS } from "./core/paint";
import { LAYOUT } from "./links";

/**
 * The parts of the full screen's bottom at the unit `p`, in px, from the chips
 * down to the window's bottom.
 */
function bottomParts(p: number) {
  return {
    /** The function chips' height. */
    chips: sized("--target-compact", p),
    /** The gap between the chips, the request and the answer. */
    gap: sized("--space-12", p),
    /** The request's box: `REQUEST_LINES` lines of the body text at a leading of 1.5. */
    request: REQUEST_LINES * sized("--text-body", p) * 1.5,
    /** One line of the answer: the subtitle's size at a leading of 1.35. */
    answerLine: sized("--text-subtitle", p) * 1.35,
    /** The footer's two lines of telemetry (60 px from the bottom), and 12 px above them. */
    footer: (60 + 12) * p,
  };
}

/**
 * The chips' top, from the bottom of a window `height` px high, in px: the
 * chips, the request's box and the answer's, each scrolling past its height,
 * the gaps between them, and the footer. The boxes are `Answer.svelte`'s.
 */
export function chipsFromBottom(height: number, p = 1): number {
  const bottom = bottomParts(p);
  const answer = answerLines(height) * bottom.answerLine;
  return Math.ceil(bottom.chips + bottom.gap + bottom.request + bottom.gap + answer + bottom.footer);
}
/** The space kept between the core's bottom and the chips, in px. */
const GAP = 8;

/**
 * The highest screen y (in px) where Sources and Activity may start: below
 * the clock column and the right corner's actions and model state.
 */
export const PANEL_MIN_TOP = 181;

/** The height the core's layer needs at the mockup's size: its top margin, the core, the gap. */
const NEEDED = LAYOUT.coreTop + LAYOUT.coreSize + GAP;

/** The room above the chips on a window `height` px high, or `null` before it has a height. */
function room(height: number, p: number): number | null {
  const above = height - chipsFromBottom(height, p);
  return above > 0 ? above : null;
}

/** The layer's scale for a window `height` px high: 1 once the core fits above the chips. */
export function stageScale(height: number, p = 1): number {
  const above = room(height, p);
  if (above === null) return 1;
  return Math.min(1, above / NEEDED);
}

/**
 * How far down the layer moves on a window `height` px high, in px: half
 * the room the core does not need, so it sits as far from the header as
 * from the chips; 0 on a window where it shrinks.
 */
export function stageOffset(height: number, p = 1): number {
  const above = room(height, p);
  if (above === null) return 0;
  return Math.max(0, (above - NEEDED) / 2);
}

/**
 * The panels' top, in the layer's px: `LAYOUT.panelTop`, or lower when
 * scaling the layer would lift them above `PANEL_MIN_TOP` on screen.
 */
export function panelTop(height: number, p = 1): number {
  const scale = stageScale(height, p);
  const offset = stageOffset(height, p);
  return Math.max(LAYOUT.panelTop, (PANEL_MIN_TOP - offset) / scale);
}

/**
 * The panels' maximum height, in the layer's px, so they stay above the
 * request and scroll on a short window; `null` before the window has a height.
 */
export function panelMaxHeight(height: number, p = 1): number | null {
  const above = room(height, p);
  if (above === null) return null;
  const scale = stageScale(height, p);
  const offset = stageOffset(height, p);
  return Math.max(0, (above - offset) / scale - panelTop(height, p));
}

/**
 * The panels on a window too narrow for links: past the function bar (24 px
 * from the side, 52 px wide, then 12 px), and narrower so the core keeps room.
 */
export const NARROW_PANELS = { margin: 88, width: 264 } as const;

/** The core of a window too narrow for the panels beside it at the mockup's size. */
export interface NarrowCore {
  /** The core's top and its scale, on screen. */
  top: number;
  scale: number;
}

/**
 * The core where the panels keep their own size: small enough to fit between
 * them and above the chips. `null` before the window has a height.
 */
export function narrowCore(width: number, height: number, p = 1): NarrowCore | null {
  const above = room(height, p);
  if (above === null) return null;
  const between = width - 2 * (NARROW_PANELS.margin + NARROW_PANELS.width);
  const scale = Math.min(stageScale(height, p), Math.max(0, between) / LAYOUT.coreSize);
  const spare = Math.max(0, above - NEEDED * scale);
  return { top: LAYOUT.coreTop * scale + spare / 2, scale };
}

/**
 * Whether the core's rings reach behind the panels of a layer `width` px wide,
 * which then take an opaque ground. A core shrunk for a narrow window fits
 * between them.
 */
export function panelsOverCore(width: number, small: NarrowCore | null): boolean {
  return small === null && width / 2 - LAYOUT.panelMargin - LAYOUT.panelWidth < RINGS_RADIUS;
}
