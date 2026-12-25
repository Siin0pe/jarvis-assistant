// How a popup's frame enters and leaves, as a pure function of when it
// opened and closed. The owner reads the time from the HUD's clock
// (`clock.ts`), never from a CSS animation: the capture bench stops CSS
// animations, and steps the demo clock to draw each GIF frame.

/** When a popup opened, and closed if it did (ms on the HUD's clock). */
export interface PopupTimes {
  openedAtMs: number;
  closedAtMs: number | null;
}

/** What the frame applies: its opacity and how far below its place it is. */
export interface FrameMotion {
  /** 0 (transparent) to 1. */
  opacity: number;
  /** Pixels below its resting place, 0 at rest. */
  offsetPx: number;
  /** `false` before it opens and once its leave has ended: nothing to mount. */
  present: boolean;
  /** `true` while the frame still moves: the owner keeps drawing frames. */
  moving: boolean;
}

/**
 * The mockups' entry (`.up` of `Popup*.dc.html`): from 14 px lower and
 * transparent, on `cubic-bezier(.2, .7, .2, 1)` (`--ease-out`). It takes
 * 0.4 s (`--duration-enter`), not the mockups' 0.7 s (JAR-574).
 */
export const ENTER = Object.freeze({ durationMs: 400, offsetPx: 14 });

/**
 * The leave, which the mockups do not draw: the entry backwards, back down
 * to `ENTER.offsetPx`, faster (0.25 s, `--duration-word`) so a closed popup
 * gets out of the way, on CSS's `ease-in`.
 */
export const LEAVE = Object.freeze({ durationMs: 250 });

/** A frame in its place. */
export const AT_REST: FrameMotion = Object.freeze({ opacity: 1, offsetPx: 0, present: true, moving: false });

const GONE: FrameMotion = Object.freeze({ opacity: 0, offsetPx: 0, present: false, moving: false });

/** The mockups' `--ease-out`, `cubic-bezier(.2, .7, .2, 1)`. */
export const easeOut = cubicBezier(0.2, 0.7, 0.2, 1);
const easeIn = cubicBezier(0.42, 0, 1, 1);

/**
 * The frame's motion at `nowMs`. With `reducedMotion`, the frame is at rest
 * as soon as it opens and gone as soon as it closes. A close during the
 * entry leaves from where the entry had got to.
 */
export function frameMotion({ openedAtMs, closedAtMs }: PopupTimes, nowMs: number, reducedMotion: boolean): FrameMotion {
  // Closed before it opened (a card due later, closed with the one before): never shown.
  if (nowMs < openedAtMs || (closedAtMs !== null && closedAtMs <= openedAtMs)) return GONE;
  if (closedAtMs === null || nowMs < closedAtMs) return entry(nowMs - openedAtMs, reducedMotion);
  const left = nowMs - closedAtMs;
  if (reducedMotion || left >= LEAVE.durationMs) return GONE;
  const from = entry(Math.max(0, closedAtMs - openedAtMs), false);
  const p = easeIn(left / LEAVE.durationMs);
  return {
    opacity: from.opacity * (1 - p),
    offsetPx: from.offsetPx + (ENTER.offsetPx - from.offsetPx) * p,
    present: true,
    moving: true,
  };
}

function entry(elapsedMs: number, reducedMotion: boolean): FrameMotion {
  if (reducedMotion || elapsedMs >= ENTER.durationMs) return AT_REST;
  const p = easeOut(elapsedMs / ENTER.durationMs);
  return { opacity: p, offsetPx: ENTER.offsetPx * (1 - p), present: true, moving: true };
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

/**
 * The rows of a popup's list come in one after another (`PopupWeb`'s
 * sources: the first 0.6 s after the popup opened, then every 0.3 s), each
 * with the frame's entry.
 */
export const STAGGER = Object.freeze({ firstMs: 600, stepMs: 300 });

/**
 * Row `index`'s motion, `elapsedMs` after its popup opened: transparent and
 * lower until its turn, then the entry. With `reducedMotion`, at rest.
 */
export function rowMotion(index: number, elapsedMs: number, reducedMotion: boolean): FrameMotion {
  return entry(elapsedMs - (STAGGER.firstMs + STAGGER.stepMs * index), reducedMotion);
}

/** How long after its popup opened a list of `count` rows is all in place: at once with `reducedMotion`. */
export function rowsSettledAfterMs(count: number, reducedMotion: boolean): number {
  return count === 0 || reducedMotion ? 0 : STAGGER.firstMs + STAGGER.stepMs * (count - 1) + ENTER.durationMs;
}
