// Draws a demo page's frames from the demo clock, at 30 a second at most
// (§ 6.5), and only while something moves: nothing runs at rest. Stopped at
// `&t=`, the clock never moves and nothing is drawn after the first frame.
// Dev only.

import type { ReplayClock } from "./replay";

/** At most 30 frames a second (§ 6.5); 1 ms early still counts as on time. */
const FRAME_MS = 1000 / 30 - 1;

/** Steps `onframe` with the clock's time while `moving` says so, after waiting for `fromMs`. */
export class DemoTicker {
  readonly #clock: ReplayClock;
  readonly #moving: () => boolean;
  readonly #onframe: (nowMs: number) => void;
  #frame: number | null = null;
  #wait: ReturnType<typeof setTimeout> | null = null;

  constructor(clock: ReplayClock, moving: () => boolean, onframe: (nowMs: number) => void) {
    this.#clock = clock;
    this.#moving = moving;
    this.#onframe = onframe;
  }

  /** Starts drawing, at once or when the clock reads `fromMs`; a running ticker goes on. */
  run(fromMs = -Infinity): void {
    if (this.#frame !== null) return;
    const until = this.#clock.delayUntil(fromMs);
    if (until === null) return;
    if (this.#wait !== null) clearTimeout(this.#wait);
    this.#wait = null;
    if (until > 0) {
      this.#wait = setTimeout(() => {
        this.#wait = null;
        this.run();
      }, until);
      return;
    }
    let last = -Infinity;
    const step = (time: number) => {
      this.#frame = null;
      if (time - last >= FRAME_MS) {
        last = time;
        this.#onframe(this.#clock.now());
      }
      if (this.#moving() || last !== time) this.#frame = requestAnimationFrame(step);
    };
    this.#frame = requestAnimationFrame(step);
  }

  /** Stops drawing and waiting. */
  stop(): void {
    if (this.#frame !== null) cancelAnimationFrame(this.#frame);
    if (this.#wait !== null) clearTimeout(this.#wait);
    this.#frame = null;
    this.#wait = null;
  }
}
