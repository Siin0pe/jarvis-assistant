// How large the full screen writes an answer, and how many lines
// the request and the answer each show before they scroll. The
// full screen writes the answer in the subtitle's size on lines counted on the
// reading width, and its box, as wide as the room, holds `ANSWER_LINES` of them; a longer answer is written
// in the body's size, on as many lines as the room under the core holds
// (`Answer.svelte`), and the box never grows over the footer. The size follows the words received: it changes once,
// when they pass what the box's lines hold, the text easing to its new size.

import { SIZES, sized } from "../../design/scale";

/**
 * Lines of the request (the section's size) shown before it scrolls: `geometry.ts`
 * keeps the room under the core.
 */
export const REQUEST_LINES = 2;

/** Lines of the answer at its full size shown before it scrolls: `geometry.ts` keeps room for them. */
export const ANSWER_LINES = 4;

/** Under this window height, the answer's box holds fewer lines: the room under the core is short. */
export const SHORT_WINDOW = 720;

/** The answer's lines at its full size on a window `height` px high. */
export function answerLines(height: number): number {
  return height > 0 && height < SHORT_WINDOW ? 2 : ANSWER_LINES;
}

/** `--leading-body` and `--target-inline` (px): the long answer's line and its row of links. */
export const LEADING_BODY = 1.5;
export const TARGET_INLINE = 24;

/**
 * The lines of a long answer that `under`, the height under the core, holds at
 * the unit `p`: the request, its files included, the two gaps and the row of
 * links take the rest. Two at least, and a line short by less than a px counts.
 */
export function longLines(under: number, request: number, p: number): number {
  const taken = request + 2 * sized("--space-8", p) + TARGET_INLINE;
  return Math.max(2, Math.floor((under - taken + 1) / (LEADING_BODY * sized("--text-body", p))));
}

/** `--width-prose` at the unit 1, in px. */
export const READING_WIDTH = 640;

/** Characters one line holds: `--text-subtitle` (21 px) in Saira Light on `--width-prose` (640 px). */
const LINE_CHARS = 60;

/**
 * Characters one line holds at the unit `p` in a box `width` px wide: the
 * reading width grows with the unit, the text only past its floor.
 */
export function lineChars(p: number, width = Number.POSITIVE_INFINITY): number {
  const reading = Math.min(1, width / (READING_WIDTH * p));
  return Math.floor((LINE_CHARS * SIZES["--text-subtitle"].size * p * reading) / sized("--text-subtitle", p));
}

/** Characters the four lines hold at the full size, at 1440 × 900. */
export const FULL_SIZE_CHARS = ANSWER_LINES * LINE_CHARS;

/** The answer's size: the subtitle's, or the body's for a long answer. */
export type AnswerSize = "full" | "compact";

/**
 * The size for an answer of `words` in a box of `lines`, a word with `line`
 * opening a new line, with `extra` lines under it (receipts, how it ended),
 * which take their room in the same box; a line holds `perLine` characters.
 */
export function answerSize(
  words: readonly { text: string; line?: boolean; gap?: boolean }[],
  lines = ANSWER_LINES,
  extra = 0,
  perLine = LINE_CHARS,
): AnswerSize {
  let chars = extra * perLine;
  for (const [i, word] of words.entries()) {
    // A space between two words, or a whole line before a line break.
    if (i > 0) chars += word.line ? perLine * (word.gap ? 2 : 1) : 1;
    chars += word.text.length;
    // Decided: the rest of a long answer is not read.
    if (chars > lines * perLine) return "compact";
  }
  return "full";
}
