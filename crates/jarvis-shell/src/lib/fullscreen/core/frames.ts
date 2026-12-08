// The loop that draws the central core and the orb: 30 frames a second, the
// most §6.5 allows, in every state that moves (JAR-226: 10 a second at rest
// looked choppy), none while the window is hidden. Each frame reads the
// store's clock, never a frame timestamp, so a demo stopped at `&t=` draws
// the same frame.
//
// Frames are drawn on the screen's repaints (`requestAnimationFrame`), on
// an even cadence (JAR-193): the next frame is due one interval after the
// previous one was *due*, not after it was drawn, and it is drawn on the
// first repaint within half a repaint of that time, so frames never fall
// two then three repaints apart (stutter). Between two frames far apart (a
// slower `intervalMs`) the loop sleeps on a timer, and wakes a few repaints
// early: on a machine without a GPU each wake costs (ENF-02).

/** At most 30 frames a second (§6.5). */
export const FRAME_MS = 1_000 / 30;

/** A repaint period no screen goes under (240 Hz): the floor of the estimate. */
const MIN_REPAINT_MS = 1_000 / 240;

/** The repaint period assumed before two repaints are seen (60 Hz). */
const DEFAULT_REPAINT_MS = 1_000 / 60;

/** Repaints the timer wakes the loop before a frame is due: room for a late timer. */
const WAKE_REPAINTS = 2;

/** The browser services the loop needs; tests give fakes. */
export interface FrameHost {
  /** Monotonic time, in ms. */
  now(): number;
  /** Calls `run` after `ms` milliseconds. */
  setTimer(run: () => void, ms: number): number;
  /** Cancels a `setTimer`. */
  clearTimer(id: number): void;
  /** Calls `run` before the next repaint, with the repaint's time (on `now`'s clock). */
  requestFrame(run: (at: number) => void): number;
  /** Cancels a `requestFrame`. */
  cancelFrame(id: number): void;
  /** Whether the window is hidden. */
  hidden(): boolean;
  /** Calls `run` when the window is shown or hidden; returns how to stop. */
  onVisibility(run: () => void): () => void;
}

/** The page's own services. */
const browserHost: FrameHost = {
  now: () => performance.now(),
  setTimer: (run, ms) => window.setTimeout(run, ms),
  clearTimer: (id) => window.clearTimeout(id),
  requestFrame: (run) => requestAnimationFrame(run),
  cancelFrame: (id) => cancelAnimationFrame(id),
  hidden: () => document.hidden,
  onVisibility: (run) => {
    document.addEventListener("visibilitychange", run);
    return () => document.removeEventListener("visibilitychange", run);
  },
};

/**
 * Calls `draw` at once, then every `intervalMs` (at least {@link FRAME_MS},
 * the default) on the screen's repaints while the window is shown, until the
 * returned function is called or `draw` returns `false` (an animation that
 * has ended).
 */
export function runFrames(
  draw: () => boolean | void,
  intervalMs: number = FRAME_MS,
  host: FrameHost = browserHost,
): () => void {
  const interval = Math.max(FRAME_MS, intervalMs);
  let timer: number | null = null;
  let frame: number | null = null;
  // When the next frame is due, on the repaints' clock.
  let due = 0;
  // The screen's repaint period, from the shortest gap seen between two.
  let repaint = DEFAULT_REPAINT_MS;
  let lastRepaint: number | null = null;
  const cancel = () => {
    if (timer !== null) host.clearTimer(timer);
    if (frame !== null) host.cancelFrame(frame);
    timer = frame = null;
    // A window shown again may be on another screen.
    repaint = DEFAULT_REPAINT_MS;
  };
  /** Draws; `false` when `draw` asked to stop, and then nothing is left running. */
  const drawNow = () => {
    if (draw() !== false) return true;
    stop();
    return false;
  };
  const onRepaint = (at: number) => {
    frame = null;
    if (lastRepaint !== null && at > lastRepaint) {
      repaint = Math.max(MIN_REPAINT_MS, Math.min(repaint, at - lastRepaint));
    }
    lastRepaint = at;
    if (at >= due - repaint / 2) {
      // On cadence; a frame drawn late (a stall) starts the cadence again
      // from here, rather than catch up with a gap under the interval (§6.5).
      due = (at - due > repaint / 2 ? at : due) + interval;
      if (!drawNow()) return;
    }
    schedule();
  };
  const wake = () => {
    timer = null;
    frame = host.requestFrame(onRepaint);
  };
  const schedule = () => {
    const sleep = due - host.now() - WAKE_REPAINTS * repaint;
    if (sleep <= 0) wake();
    else timer = host.setTimer(wake, sleep);
  };
  const sync = () => {
    if (host.hidden()) cancel();
    else if (timer === null && frame === null) {
      due = host.now() + interval;
      if (drawNow()) schedule();
    }
  };
  const stopVisibility = host.onVisibility(sync);
  function stop(): void {
    stopVisibility();
    cancel();
  }
  sync();
  return stop;
}
