// The time an animation draws with, read from the store's clock (never from
// a frame timestamp), so a demo capture at `&t=` shows the exact frame of
// that instant (JAR-133). It moves only while an animation runs, at 30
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

  /** Refreshes `now` frame by frame until the clock passes `untilMs`. */
  runUntil(untilMs: number): void {
    this.now = this.clock.now();
    this.#until = Math.max(this.#until, untilMs);
    if (this.#frame === null && this.now < this.#until) this.#frame = requestAnimationFrame(this.#tick);
  }

  /** Stops refreshing. */
  stop(): void {
    if (this.#frame !== null) cancelAnimationFrame(this.#frame);
    this.#frame = null;
  }

  #tick = (frameMs: number): void => {
    this.#frame = null;
    if (frameMs - this.#last >= FRAME_MS) {
      this.#last = frameMs;
      this.now = this.clock.now();
    }
    if (this.now < this.#until) this.#frame = requestAnimationFrame(this.#tick);
  };
}
