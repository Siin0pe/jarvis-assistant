// When each word of the answer appears on the full screen: at
// the earliest when it arrived, and never closer than `WORD_STEP_MS` to the
// word before, so a delta of several words is still written word by word,
// as in the mockup (`Main.dc.html`: one word every 0.09 s, each fading in
// over 0.25 s). An answer read aloud also waits for the voice: a word
// appears once the voice starts its sentence, or once the voice reads no
// more of the answer, so the text goes at the pace of the voice and not of
// the model. Presentation only: the store keeps when each word arrived and
// how far the voice reads.

import type { Answer, AnswerWord, Voiced } from "../../stores/answer";

/** The mockup's gap between two words, in milliseconds. */
export const WORD_STEP_MS = 90;

/** The mockup's fade of a word (`--duration-word`), in milliseconds. */
export const WORD_FADE_MS = 250;

/**
 * The times words appear, extended as words arrive and as the voice reads
 * them: the words of an answer only grow, and so does how far the voice
 * reads, so the times already known are kept, not computed again. A word
 * the voice has not reached has no time yet, nor have the words after it.
 */
export class Reveal {
  readonly #step: number;
  readonly #times: number[] = [];
  /** The first sentence the voice started that may reach the next word. */
  #sentence = 0;

  /** `step`: the gap between two words; 0 shows each word once it may appear. */
  constructor(step = WORD_STEP_MS) {
    this.#step = step;
  }

  /** The time each word of `answer` appears, as far as known; computes only the new ones. */
  times(answer: Answer): readonly number[] {
    const { words, voiced } = answer;
    for (let i = this.#times.length; i < words.length; i += 1) {
      const ready = this.#ready(words[i], voiced);
      if (ready === null) break;
      const previous = this.#times.at(-1);
      this.#times.push(previous === undefined ? ready : Math.max(ready, previous + this.#step));
    }
    return this.#times;
  }

  /** When `word` may appear: once it arrived and, read aloud, once the voice reached it. */
  #ready(word: AnswerWord, voiced: Voiced | null): number | null {
    if (voiced === null) return word.atMs;
    const { reached, freeAtMs } = voiced;
    while (this.#sentence < reached.length && reached[this.#sentence].end < word.end) this.#sentence += 1;
    const heard = reached[this.#sentence]?.atMs ?? null;
    const at = heard === null ? freeAtMs : freeAtMs === null ? heard : Math.min(heard, freeAtMs);
    return at === null ? null : Math.max(word.atMs, at);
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
export function opacityAt(at: number, now: number): number {
  return Math.min(1, Math.max(0, (now - at) / WORD_FADE_MS));
}
