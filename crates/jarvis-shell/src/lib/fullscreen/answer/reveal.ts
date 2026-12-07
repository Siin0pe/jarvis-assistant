// When each word of the answer appears on the full screen (JAR-143): at
// the earliest when it arrived, and never closer than `WORD_STEP_MS` to the
// word before, so a delta of several words is still written word by word,
// as in the mockup (`Main.dc.html`: one word every 0.09 s, each fading in
// over 0.25 s). Presentation only: the store keeps when each word arrived.

import type { AnswerWord } from "../../stores/answer";

/** The mockup's gap between two words, in milliseconds. */
export const WORD_STEP_MS = 90;

/** The mockup's fade of a word (`--duration-word`), in milliseconds. */
export const WORD_FADE_MS = 250;

/** The caret's blink (`--duration-caret`): shown half of it, in milliseconds. */
export const CARET_BLINK_MS = 1_000;

/** How a word appears. */
export interface Pace {
  /** Least time between two words. */
  stepMs: number;
  /** Its fade in. */
  fadeMs: number;
}

/** The mockup's pace. */
export const MOCKUP_PACE: Pace = { stepMs: WORD_STEP_MS, fadeMs: WORD_FADE_MS };

/** With less motion asked for: each word as it arrives, with no fade. */
export const STILL_PACE: Pace = { stepMs: 0, fadeMs: 0 };

/**
 * The times words appear, extended as words arrive: the words of an answer
 * only grow, so the times already known are kept, not computed again.
 */
export class Reveal {
  readonly #times: number[] = [];

  constructor(readonly pace: Pace) {}

  /** The time each of `words` appears; computes only the new ones. */
  times(words: readonly AnswerWord[]): readonly number[] {
    for (let i = this.#times.length; i < words.length; i += 1) {
      const previous = this.#times.at(-1);
      const at = words[i].atMs;
      this.#times.push(previous === undefined ? at : Math.max(at, previous + this.pace.stepMs));
    }
    return this.#times;
  }
}

/** How many of the words whose times are `times` (ascending) have appeared at `now`. */
export function shownCount(times: readonly number[], now: number): number {
  let low = 0;
  let high = times.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (times[middle] <= now) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** A word's opacity at `now`, 0 to 1, for a word that appears at `at`. */
export function opacityAt(at: number, now: number, fadeMs: number): number {
  if (fadeMs <= 0) return now >= at ? 1 : 0;
  return Math.min(1, Math.max(0, (now - at) / fadeMs));
}

/** Whether the caret shows at `now`; it blinks from `since`, steady when `blink` is off. */
export function caretShown(since: number, now: number, blink: boolean): boolean {
  if (!blink) return true;
  return Math.floor(Math.max(0, now - since) / (CARET_BLINK_MS / 2)) % 2 === 0;
}
