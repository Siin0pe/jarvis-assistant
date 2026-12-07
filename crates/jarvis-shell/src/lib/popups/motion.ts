// How a popup's frame enters and leaves, as a pure function of the time
// since it opened or started to close. The owner reads that time from the
// HUD's clock (`clock.ts`), never from a CSS animation: the capture bench
// stops CSS animations, and steps the demo clock to draw each GIF frame.

/** Where a popup is in its life, and since when (ms on the HUD's clock). */
export type PopupPhase =
  | { state: "opening"; sinceMs: number }
  | { state: "closing"; sinceMs: number };

/** What the frame applies: its opacity and how far below its place it is. */
export interface FrameMotion {
  /** 0 (transparent) to 1. */
  opacity: number;
  /** Pixels below its resting place, 0 at rest. */
  offsetPx: number;
  /** `false` once the leave has ended: the owner may unmount the frame. */
  present: boolean;
  /** `true` while the frame still moves: the owner keeps drawing frames. */
  moving: boolean;
}

/**
 * The mockups' entry (`.up` of `Popup*.dc.html`): 0.7 s, from 14 px lower
 * and transparent, on `cubic-bezier(.2, .7, .2, 1)` (`--ease-out`,
 * `--duration-enter`).
 */
export const ENTER = Object.freeze({ durationMs: 700, offsetPx: 14 });

/**
 * The leave, which the mockups do not draw: the entry backwards, faster
 * (0.25 s, `--duration-word`) so a closed popup gets out of the way, on
 * CSS's `ease-in`.
 */
export const LEAVE = Object.freeze({ durationMs: 250, offsetPx: 14 });

const easeOut = cubicBezier(0.2, 0.7, 0.2, 1);
const easeIn = cubicBezier(0.42, 0, 1, 1);

const AT_REST: FrameMotion = Object.freeze({ opacity: 1, offsetPx: 0, present: true, moving: false });
const GONE: FrameMotion = Object.freeze({ opacity: 0, offsetPx: 0, present: false, moving: false });

/**
 * The frame's motion `nowMs` into `phase`. With `reducedMotion`, the frame
 * is at rest as soon as it opens and gone as soon as it closes.
 */
export function frameMotion(phase: PopupPhase, nowMs: number, reducedMotion: boolean): FrameMotion {
  const elapsed = Math.max(0, nowMs - phase.sinceMs);
  if (phase.state === "opening") {
    if (reducedMotion || elapsed >= ENTER.durationMs) return AT_REST;
    const p = easeOut(elapsed / ENTER.durationMs);
    return { opacity: p, offsetPx: ENTER.offsetPx * (1 - p), present: true, moving: true };
  }
  if (reducedMotion || elapsed >= LEAVE.durationMs) return GONE;
  const p = easeIn(elapsed / LEAVE.durationMs);
  return { opacity: 1 - p, offsetPx: LEAVE.offsetPx * p, present: true, moving: true };
}

/**
 * CSS's `cubic-bezier(x1, y1, x2, y2)` as a function of the progress in
 * time (0 to 1), solved for `x` by bisection: exact to 1e-6, which no pixel
 * shows. 25 lines did not justify a dependency (`bezier-easing` solves the
 * same curve with Newton's method and a sample table).
 */
export function cubicBezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  const at = (a: number, b: number, s: number) => {
    // B(s) for a curve from 0 to 1 with control points a and b.
    const u = 1 - s;
    return 3 * u * u * s * a + 3 * u * s * s * b + s * s * s;
  };
  return (t) => {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    let lo = 0;
    let hi = 1;
    let s = t;
    for (let i = 0; i < 40; i++) {
      const x = at(x1, x2, s);
      if (Math.abs(x - t) < 1e-7) break;
      if (x < t) lo = s;
      else hi = s;
      s = (lo + hi) / 2;
    }
    return at(y1, y2, s);
  };
}
