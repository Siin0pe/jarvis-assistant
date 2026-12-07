// « Regarder l'écran » (`PopupEcran`, JAR-162): what the HUD draws while
// the user chooses an area and Jarvis looks at it, as pure functions of the
// HUD's clock, so the capture bench steps them frame by frame. What Jarvis
// saw and answered comes from the screen plugin (JAR-25); the HUD only shows it.

import { cubicBezier } from "../motion";

/** What the user asks Jarvis to look at: an area drawn, a window, or the whole screen. */
export type LookMode = "zone" | "window" | "screen";

/** The modes, in the toolbar's order. */
export const LOOK_MODES: readonly LookMode[] = Object.freeze(["zone", "window", "screen"]);

/** A rectangle of the screen, in CSS pixels of the overlay. */
export interface LookRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * Where the look is: the user chooses the area, Jarvis looks at it (the
 * scan line runs), or Jarvis answered (the card is open).
 */
export type LookPhase = "choosing" | "looking" | "answered";

/** What Jarvis answered about the area: the user's question and the answer. */
export interface ScreenAnswer {
  question: string;
  answer: string;
}

/**
 * The selection's marching ants (`.sel` of `PopupEcran.dc.html`): dashes of
 * 6 px every 12 px, moving 24 px each 1.2 s, linearly, around the area.
 */
export const ANTS = Object.freeze({ dashPx: 12, travelPx: 24, periodMs: 1200 });

/** How far the dashes have moved at `nowMs`, 0 to `ANTS.travelPx`; still with `reducedMotion`. */
export function antsOffsetPx(nowMs: number, reducedMotion: boolean): number {
  if (reducedMotion) return 0;
  const phase = (((nowMs % ANTS.periodMs) + ANTS.periodMs) % ANTS.periodMs) / ANTS.periodMs;
  return phase * ANTS.travelPx;
}

/**
 * The scan line (`.scan`): it sweeps the area from top to bottom in 2.4 s on
 * `cubic-bezier(.5, 0, .5, 1)`, fading in over its first tenth and out over
 * its last, then starts again while Jarvis looks.
 */
export const SCAN = Object.freeze({ periodMs: 2400, fade: 0.1, lineHeightPx: 2 });

const scanEase = cubicBezier(0.5, 0, 0.5, 1);

/** Where the scan line is: pixels from the area's top, and its opacity. */
export interface ScanLine {
  offsetPx: number;
  opacity: number;
}

/**
 * The scan line `elapsedMs` after Jarvis started looking, over an area
 * `heightPx` tall; `null` before then and with `reducedMotion`, which shows
 * no line: a still line would read as part of the picture.
 */
export function scanLine(elapsedMs: number, heightPx: number, reducedMotion: boolean): ScanLine | null {
  if (reducedMotion || elapsedMs < 0) return null;
  const p = (elapsedMs % SCAN.periodMs) / SCAN.periodMs;
  // Each stretch between two keyframes of the mockup is eased on its own,
  // as CSS does: the move has two (0 % and 100 %), the fade four.
  let opacity = 1;
  if (p < SCAN.fade) opacity = scanEase(p / SCAN.fade);
  else if (p > 1 - SCAN.fade) opacity = 1 - scanEase((p - (1 - SCAN.fade)) / SCAN.fade);
  return { offsetPx: Math.max(0, heightPx - SCAN.lineHeightPx) * scanEase(p), opacity };
}
