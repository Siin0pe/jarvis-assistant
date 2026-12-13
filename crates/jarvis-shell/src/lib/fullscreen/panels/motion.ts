// How the full screen's panels and their lines move, as pure functions of
// the store's clock, the popups' curves and durations (`popups/motion.ts`):
// a panel slides in with its first step and out when its turn gives way to
// another, a line grows in from nothing, and what a line's right column
// says fades in when it changes. The capture bench steps the demo clock,
// so a stopped demo draws the same frame at every run. With reduced motion
// everything is at rest at once (ENF-07).

import { ENTER, easeOut, frameMotion, type FrameMotion } from "../../popups/motion";
import type { ActivityRows } from "./activity";

/** A time the line came in, `null` (drawn in place) read as long ago. */
const since = (atMs: number | null) => atMs ?? Number.NEGATIVE_INFINITY;

/** A line's entrance: its height, opacity and offset grow with `opacity` from 0 to 1. */
export function lineMotion(shownAtMs: number | null, nowMs: number, still: boolean): FrameMotion {
  return frameMotion({ openedAtMs: since(shownAtMs), closedAtMs: null }, nowMs, still);
}

/**
 * How long a new word in a line's right column takes to fade in: the
 * answer's words' 0.25 s (`--duration-word`).
 */
export const STATUS_FADE_MS = 250;

/** The opacity of a line's right column, `changedAtMs` being when it last changed. */
export function statusOpacity(changedAtMs: number | null, nowMs: number, still: boolean): number {
  if (still || changedAtMs === null) return 1;
  return easeOut(Math.max(0, nowMs - changedAtMs) / STATUS_FADE_MS);
}

/** A panel's coming in at `shownAtMs` and going at `leftAtMs`, when it went. */
export function panelMotion(shownAtMs: number | null, leftAtMs: number | null, nowMs: number, still: boolean): FrameMotion {
  return frameMotion({ openedAtMs: since(shownAtMs), closedAtMs: leftAtMs }, nowMs, still);
}

/** Whether a line of `activity` still moves at `nowMs`: the owner keeps drawing frames. */
export function activityMoves(activity: ActivityRows, nowMs: number): boolean {
  const recent = (atMs: number | null, ms: number) => atMs !== null && nowMs - atMs < ms;
  return activity.rows.some(
    (row) =>
      recent(row.shownAtMs, ENTER.durationMs) ||
      recent(row.changedAtMs, STATUS_FADE_MS) ||
      row.steps.some((step) => recent(step.shownAtMs, ENTER.durationMs) || recent(step.changedAtMs, STATUS_FADE_MS)),
  );
}
