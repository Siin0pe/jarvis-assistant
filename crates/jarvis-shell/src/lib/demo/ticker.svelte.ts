// The time a popup demo draws at (JAR-163): stopped at `&t=`, the demo
// clock's instant, for the capture bench; running, the clock read at 30
// frames a second at most (§ 6.5), only while something moves, so a demo at
// rest draws nothing. Dev only.

import type { ReplayClock } from "./replay";

/** At most 30 frames a second; 1 ms early still counts as on time. */
const FRAME_MS = 1000 / 30 - 1;

/** The demo clock's time, read on animation frames while `moving` says so. */
export class DemoTicker {
  now = $state(0);
  #frame: number | null = null;
  #wait: ReturnType<typeof setTimeout> | null = null;

  /**
   * `moving(now)` says whether the scene still changes at `now`; `startsAtMs`
   * is when it first does (the popup's opening), waited for with a timer.
   */
  constructor(
    private readonly clock: ReplayClock,
    private readonly frozen: boolean,
    private readonly moving: (nowMs: number) => boolean,
  ) {
    this.now = clock.now();
  }

  /** Draws frames until the scene rests, waiting first until `startsAtMs`. */
  run(startsAtMs: number): void {
    if (this.frozen || this.#frame !== null) return;
    if (this.#wait !== null) clearTimeout(this.#wait);
    const until = this.clock.delayUntil(startsAtMs) ?? 0;
    if (until > 0) {
      this.#wait = setTimeout(() => {
        this.#wait = null;
        this.run(startsAtMs);
      }, until);
      return;
    }
    let last = -Infinity;
    const step = (time: number) => {
      this.#frame = null;
      if (time - last >= FRAME_MS) {
        last = time;
        this.now = this.clock.now();
      }
      if (this.moving(this.now) || last !== time) this.#frame = requestAnimationFrame(step);
    };
    this.#frame = requestAnimationFrame(step);
  }

  /** Stops drawing. */
  stop(): void {
    if (this.#frame !== null) cancelAnimationFrame(this.#frame);
    if (this.#wait !== null) clearTimeout(this.#wait);
    this.#frame = null;
    this.#wait = null;
  }
}
