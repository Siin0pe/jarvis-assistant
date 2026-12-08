// The wake's ripple (JAR-183): at each `listen.woke`, a ring leaves the
// orb's and the central core's heart and fades out, so the user sees at
// once that Jarvis heard « Jarvis », even in a conversation already
// listening, where the state does not change. Read on the HUD's clock, as
// every other frame, so a stopped demo draws the same image.

import type { HudState } from "./stores/hud";

/** How long the ripple lasts after the wake, in milliseconds. */
export const WAKE_RIPPLE_MS = 700;

/** The ripple at one instant. */
export interface Ripple {
  /** From 0 (at the heart) to 1 (at its widest), eased out. */
  spread: number;
  /** From 1 to 0. */
  opacity: number;
}

/**
 * The ripple at `nowMs` of a wake at `wokeAtMs`, or `null` before it, once
 * it ended, and with no wake. With less motion (ENF-07) the ring does not
 * move: it shows at its widest, fully seen, for the same time, since a wake
 * in a conversation already listening changes nothing else on screen.
 */
export function wakeRipple(nowMs: number, wokeAtMs: number | null, still: boolean): Ripple | null {
  if (wokeAtMs === null) return null;
  const t = (nowMs - wokeAtMs) / WAKE_RIPPLE_MS;
  if (t < 0 || t >= 1) return null;
  if (still) return { spread: 1, opacity: 1 };
  return { spread: 1 - (1 - t) ** 3, opacity: 1 - t };
}

/** When the last wake in `state` came, `null` before any (`listen.woke`). */
export function wokeAt(state: HudState): number | null {
  return state.woke?.sinceMs ?? null;
}

/**
 * How long the ring of a wake at `wokeAtMs` still shows at `nowMs`, or
 * `null` when it does not show: what a still drawing waits before it
 * removes the ring.
 */
export function rippleLeftMs(nowMs: number, wokeAtMs: number | null): number | null {
  if (wokeAtMs === null) return null;
  const left = wokeAtMs + WAKE_RIPPLE_MS - nowMs;
  return left > 0 && left <= WAKE_RIPPLE_MS ? left : null;
}

/** The same ripples: nothing to draw anew. */
export function sameRipple(a: Ripple | null, b: Ripple | null): boolean {
  return a === b || (a !== null && b !== null && a.spread === b.spread && a.opacity === b.opacity);
}
