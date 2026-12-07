import { describe, expect, it } from "vitest";
import type { AnswerWord } from "../../stores/answer";
import { MOCKUP_PACE, Reveal, STILL_PACE, caretShown, opacityAt, shownCount } from "./reveal";

function words(...times: number[]): AnswerWord[] {
  return times.map((atMs, i) => ({ text: `w${i}`, atMs, line: false }));
}

describe("the answer is written word by word", () => {
  it("spreads the words of one delta 90 ms apart", () => {
    expect(new Reveal(MOCKUP_PACE).times(words(1_000, 1_000, 1_000))).toEqual([1_000, 1_090, 1_180]);
  });

  it("shows a word that arrives late when it arrives", () => {
    expect(new Reveal(MOCKUP_PACE).times(words(1_000, 1_500))).toEqual([1_000, 1_500]);
  });

  it("with less motion, shows each word when it arrives", () => {
    expect(new Reveal(STILL_PACE).times(words(1_000, 1_000, 1_200))).toEqual([1_000, 1_000, 1_200]);
  });

  it("keeps the times already known when words are added", () => {
    const reveal = new Reveal(MOCKUP_PACE);
    const all = words(0, 0, 0);
    const first = reveal.times(all.slice(0, 2));
    expect(first).toEqual([0, 90]);
    expect(reveal.times(all)).toEqual([0, 90, 180]);
  });

  it("counts the words shown at an instant", () => {
    const times = [0, 90, 180, 400];
    expect(shownCount(times, -1)).toBe(0);
    expect(shownCount(times, 0)).toBe(1);
    expect(shownCount(times, 179)).toBe(2);
    expect(shownCount(times, 180)).toBe(3);
    expect(shownCount(times, 10_000)).toBe(4);
  });

  it("fades a word in over 250 ms, and not at all with less motion", () => {
    expect(opacityAt(1_000, 1_000, 250)).toBe(0);
    expect(opacityAt(1_000, 1_125, 250)).toBe(0.5);
    expect(opacityAt(1_000, 1_500, 250)).toBe(1);
    expect(opacityAt(1_000, 1_000, 0)).toBe(1);
  });

  it("blinks the caret every half second, or keeps it shown", () => {
    expect(caretShown(0, 100, true)).toBe(true);
    expect(caretShown(0, 600, true)).toBe(false);
    expect(caretShown(0, 1_100, true)).toBe(true);
    expect(caretShown(0, 600, false)).toBe(true);
  });
});
