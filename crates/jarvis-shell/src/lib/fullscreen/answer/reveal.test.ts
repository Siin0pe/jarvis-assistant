import { describe, expect, it } from "vitest";
import { emptyAnswer, free, reach, type Answer, type AnswerWord } from "../../stores/answer";
import { Reveal, opacityAt, shownCount } from "./reveal";

/** Words of three characters, one space apart: word `i` ends at `4 * i + 3`. */
function words(...times: number[]): AnswerWord[] {
  return times.map((atMs, i) => ({ text: `w${i}.`, atMs, line: false, end: 4 * i + 3 }));
}

/** An answer of `list`, shown as it comes, or read aloud. */
function answer(list: AnswerWord[], voiced = false): Answer {
  return { ...emptyAnswer(voiced), words: list };
}

describe("the answer is written word by word", () => {
  it("spreads the words of one delta 90 ms apart", () => {
    expect(new Reveal().times(answer(words(1_000, 1_000, 1_000)))).toEqual([1_000, 1_090, 1_180]);
  });

  it("shows a word that arrives late when it arrives", () => {
    expect(new Reveal().times(answer(words(1_000, 1_500)))).toEqual([1_000, 1_500]);
  });

  it("keeps the times already known when words are added", () => {
    const reveal = new Reveal();
    const all = words(0, 0, 0);
    const first = reveal.times(answer(all.slice(0, 2)));
    expect(first).toEqual([0, 90]);
    expect(reveal.times(answer(all))).toEqual([0, 90, 180]);
  });

  it("counts the words shown at an instant", () => {
    const times = [0, 90, 180, 400];
    expect(shownCount(times, -1)).toBe(0);
    expect(shownCount(times, 0)).toBe(1);
    expect(shownCount(times, 179)).toBe(2);
    expect(shownCount(times, 180)).toBe(3);
    expect(shownCount(times, 10_000)).toBe(4);
  });

  it("fades a word in over 250 ms", () => {
    expect(opacityAt(1_000, 1_000)).toBe(0);
    expect(opacityAt(1_000, 1_125)).toBe(0.5);
    expect(opacityAt(1_000, 1_500)).toBe(1);
  });
});

describe("an answer read aloud goes at the pace of the voice", () => {
  it("shows nothing before the voice starts", () => {
    expect(new Reveal().times(answer(words(0, 0, 0), true))).toEqual([]);
  });

  it("shows a sentence once the voice starts it, its words still written one by one", () => {
    const read = answer(words(0, 0, 0, 0), true);
    const reveal = new Reveal();
    // The first sentence is « w0. w1. », which ends at 7.
    reach(read, 7, 2_000);
    expect(reveal.times(read)).toEqual([2_000, 2_090]);
    // The voice starts the rest 3 s later: the model wrote it long before.
    reach(read, 15, 5_000);
    expect(reveal.times(read)).toEqual([2_000, 2_090, 5_000, 5_090]);
  });

  it("shows the rest as it comes once the voice reads no more of it", () => {
    const read = answer(words(0, 0, 3_000), true);
    const reveal = new Reveal();
    reach(read, 3, 1_000);
    free(read, 1_500);
    expect(reveal.times(read)).toEqual([1_000, 1_500, 3_000]);
  });

  it("never shows a word before it arrived", () => {
    const read = answer(words(0, 4_000), true);
    reach(read, 7, 1_000);
    expect(new Reveal().times(read)).toEqual([1_000, 4_000]);
  });

  it("with less motion, shows each word once the voice reached it, all at once", () => {
    const read = answer(words(0, 0, 0), true);
    reach(read, 7, 2_000);
    expect(new Reveal(0).times(read)).toEqual([2_000, 2_000]);
  });
});
