// The time the answer draws with, read from the HUD's clock at most 30
// times a second (§ 6.5), and only while something moves: no frame is
// asked for at rest (ENF-02). `requestAnimationFrame` is not called in a
// hidden window, so a hidden answer is frozen too.

import type { Clock } from "../../clock";

/** The most frames a second (§ 6.5). */
export const MAX_FPS = 30;

/** A clock reading that Svelte tracks. */
export class FrameTime {
  /** The clock's time at the last frame drawn. */
  now: number;

  constructor(private readonly clock: Clock) {
    this.now = $state(clock.now());
  }

  /** Reads the clock at each frame, at most `MAX_FPS` a second, until the returned function is called. */
  run(): () => void {
    let last = -Infinity;
    const frame = (at: number) => {
      id = requestAnimationFrame(frame);
      if (at - last < 1_000 / MAX_FPS - 1) return;
      last = at;
      this.now = this.clock.now();
    };
    this.now = this.clock.now();
    let id = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(id);
  }
}
