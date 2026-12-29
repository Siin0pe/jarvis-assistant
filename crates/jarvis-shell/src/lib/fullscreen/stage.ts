// The core's layer in the full screen: drawn for the mockup's
// 900 px, it shrinks on a lower window so the core ends above the chips,
// which sit `chipsFromBottom` above the bottom
// (`Fullscreen.svelte`). On a higher window it moves down instead, so the
// core sits in the middle of the room between the header and the chips.
// The bottom keeps room for a long request and a long answer,
// each in its own box, so the core moves up a little to leave it.
import { REQUEST_LINES, answerLines } from "./answer/size";
import { LAYOUT } from "./links";

/** The parts of the full screen's bottom, in px, from the chips down to the window's bottom. */
export const BOTTOM = {
  /** The function chips' height. */
  chips: 36,
  /** The gap between the chips, the request and the answer (`--space-12`). */
  gap: 12,
  /** The request's box: `REQUEST_LINES` lines of 16 px (`--text-body`) at a leading of 1.5. */
  request: REQUEST_LINES * 16 * 1.5,
  /** One line of the answer: 28 px (`--text-title`) at a leading of 1.4. */
  answerLine: 28 * 1.4,
  /** The footer's two lines of telemetry (60 px from the bottom), and 12 px above them. */
  footer: 60 + 12,
} as const;

/**
 * The chips' top, from the bottom of a window `height` px high, in px: the
 * chips, the request's box and the answer's, each scrolling past its height,
 * the gaps between them, and the footer. The boxes are `Answer.svelte`'s.
 */
export function chipsFromBottom(height: number): number {
  const answer = answerLines(height) * BOTTOM.answerLine;
  return Math.ceil(BOTTOM.chips + BOTTOM.gap + BOTTOM.request + BOTTOM.gap + answer + BOTTOM.footer);
}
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
  const above = height - chipsFromBottom(height);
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
export function narrowCore(width: number, height: number): NarrowCore | null {
  const above = room(height);
  if (above === null) return null;
  const between = width - 2 * (NARROW_PANELS.margin + NARROW_PANELS.width);
  const scale = Math.min(stageScale(height), Math.max(0, between) / LAYOUT.coreSize);
  const spare = Math.max(0, above - NEEDED * scale);
  return { top: LAYOUT.coreTop * scale + spare / 2, scale };
}

/** The bottom of what the header draws over the core, in px: the bar of functions across the top. */
const HEADER_BOTTOM = 72;

/** The widest the action's card gets, in px: a line of its name in display size. */
const CARD_WIDTH = 480;

/**
 * Below either, in px, the card takes its small layout (`ActionCard.svelte`).
 * The height is the large one's with every line it may hold: two of request
 * (42), of name (97) and of result (48), the button (36), three gaps of 16
 * and 32 above and below.
 */
const CARD_ROOMY = { width: 360, height: 336 } as const;

/** The notices' own width and their distance from the window's side, in px (`NoticeStack.svelte` holds the width too). */
export const NOTICES = { width: 340, margin: 48 } as const;

/** Where the action's card sits, in px on screen: over the core, on its centre. */
export interface CardPlace {
  centreY: number;
  width: number;
  maxHeight: number;
  /** Whether the room asks for the small layout. */
  compact: boolean;
}

/**
 * The action's card over the core: between the panels' columns, under the
 * header and above the chips. `null` before the window has a size.
 */
export function cardPlace(width: number, height: number, smallCore: NarrowCore | null): CardPlace | null {
  const above = room(height);
  if (above === null || width <= 0) return null;
  const half = LAYOUT.coreSize / 2;
  const centreY =
    smallCore === null
      ? stageOffset(height) + (LAYOUT.coreTop + half) * stageScale(height)
      : smallCore.top + half * smallCore.scale;
  // From the centre to the panels' inner edges: they shrink with the layer, towards the centre.
  const clear =
    smallCore === null
      ? (width / 2 - LAYOUT.panelMargin - LAYOUT.panelWidth) * stageScale(height)
      : width / 2 - NARROW_PANELS.margin - NARROW_PANELS.width;
  const wide = Math.max(0, Math.min(CARD_WIDTH, 2 * (clear - GAP)));
  const maxHeight = Math.max(0, 2 * Math.min(centreY - HEADER_BOTTOM, above - GAP - centreY));
  return {
    centreY,
    width: wide,
    maxHeight,
    compact: wide < CARD_ROOMY.width || maxHeight < CARD_ROOMY.height,
  };
}

/** The notices' width on a window `width` px wide, in px: narrower than their own where they would cover the action's card. */
export function noticesWidth(width: number, card: CardPlace | null): number {
  if (card === null) return NOTICES.width;
  return Math.min(NOTICES.width, Math.floor(width / 2 - card.width / 2 - GAP - NOTICES.margin));
}
