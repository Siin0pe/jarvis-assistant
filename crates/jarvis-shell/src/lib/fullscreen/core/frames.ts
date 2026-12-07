// The loop that draws the central core: one frame every `intervalMs`, never
// faster than 30 a second (§6.5), none while the window is hidden. Each
// frame reads the store's clock, never a frame timestamp, so a demo stopped
// at `&t=` draws the same frame. The loop sleeps on a timer between frames
// rather than waking at every repaint of the screen: on a machine without
// a GPU each wake costs (ENF-02).

/** At most 30 frames a second (§6.5). */
export const FRAME_MS = 1_000 / 30;

/**
 * The timer wakes this much before a frame is due, so the repaint it waits
 * for (up to 16.7 ms at 60 Hz) does not add to the interval.
 */
const EARLY_MS = 12;

/** The browser services the loop needs; tests give fakes. */
export interface FrameHost {
  /** Monotonic time, in ms. */
  now(): number;
  /** Calls `run` after `ms` milliseconds. */
  setTimer(run: () => void, ms: number): number;
  /** Cancels a `setTimer`. */
  clearTimer(id: number): void;
  /** Calls `run` before the next repaint. */
  requestFrame(run: () => void): number;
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
 * Calls `draw` at once, then every `intervalMs` (at least {@link FRAME_MS})
 * while the window is shown, until the returned function is called or
 * `draw` returns `false` (an animation that has ended).
 */
export function runFrames(
  draw: () => boolean | void,
  intervalMs: number,
  host: FrameHost = browserHost,
): () => void {
  const interval = Math.max(FRAME_MS, intervalMs);
  let timer: number | null = null;
  let frame: number | null = null;
  let drawnAt = -Infinity;
  const cancel = () => {
    if (timer !== null) host.clearTimer(timer);
    if (frame !== null) host.cancelFrame(frame);
    timer = frame = null;
  };
  let ended = false;
  /** Draws; `false` when `draw` asked to stop, and then nothing is left running. */
  const drawNow = () => {
    drawnAt = host.now();
    if (draw() !== false) return true;
    ended = true;
    stop();
    return false;
  };
  const schedule = () => {
    const wait = Math.max(0, interval - (host.now() - drawnAt) - EARLY_MS);
    timer = host.setTimer(() => {
      timer = null;
      // Drawn before the next repaint, never between two.
      frame = host.requestFrame(() => {
        frame = null;
        // A repaint that came early waits for the next one.
        if (host.now() - drawnAt >= interval - EARLY_MS / 2 && !drawNow()) return;
        schedule();
      });
    }, wait);
  };
  const sync = () => {
    if (host.hidden()) cancel();
    else if (timer === null && frame === null && !ended && drawNow()) schedule();
  };
  const stopVisibility = host.onVisibility(sync);
  function stop(): void {
    stopVisibility();
    cancel();
  }
  sync();
  return stop;
}
