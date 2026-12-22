// The time an animation draws with, read from the store's clock (never from
// a frame timestamp), so a demo capture at `&t=` shows the exact frame of
// that instant. It moves only while an animation runs, at 30
// frames per second at most (§ 6.5), and not at all while the window is
// hidden: the browser pauses `requestAnimationFrame` there.

import type { Clock } from "../clock";

/** The longest a frame may stay: 30 frames per second at most (§ 6.5). */
const FRAME_MS = 1000 / 30;

/** The clock's time, refreshed frame by frame until a given instant. */
export class Ticker {
  /** The clock's time at the last frame drawn. */
  now = $state(0);
  #frame: number | null = null;
  #until = 0;
  #last = -Infinity;

  constructor(readonly clock: Clock) {
    this.now = clock.now();
  }

  /**
   * Refreshes `now` frame by frame until the clock passes `untilMs`. It
   * only writes `now`, never reads it: an effect that calls it would
   * otherwise depend on the value it writes and run again at each call.
   */
  runUntil(untilMs: number): void {
    const now = this.clock.now();
    this.now = now;
    this.#until = Math.max(this.#until, untilMs);
    if (this.#frame === null && now < this.#until) this.#frame = requestAnimationFrame(this.#tick);
  }

  /** Stops refreshing. */
  stop(): void {
    if (this.#frame !== null) cancelAnimationFrame(this.#frame);
    this.#frame = null;
  }

  #tick = (frameMs: number): void => {
    this.#frame = null;
    const now = this.clock.now();
    // The last frame is drawn however soon it comes: nothing follows it.
    if (now >= this.#until || frameMs - this.#last >= FRAME_MS) {
      this.#last = frameMs;
      this.now = now;
    }
    if (now < this.#until) this.#frame = requestAnimationFrame(this.#tick);
  };
}
