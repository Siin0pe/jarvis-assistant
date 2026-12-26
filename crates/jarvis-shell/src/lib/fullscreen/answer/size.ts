// How large the full screen writes an answer, and how many lines
// the request and the answer each show before they scroll. The
// mockup writes the answer at 25 px on lines of 820 px, and its box holds
// `ANSWER_LINES` of them; a longer answer is written smaller, so more of it
// reads without scrolling, and the box never grows over the footer. The
// size follows the words received: it changes once, when they pass what
// the box's lines hold, the text easing to its new size.

/** Lines of the request (17 px) shown before it scrolls: `stage.ts` keeps room for them. */
export const REQUEST_LINES = 2;

/** Lines of the answer at the mockup's 25 px shown before it scrolls: `stage.ts` keeps room for them. */
export const ANSWER_LINES = 4;

/** Characters one line holds: `--text-answer` (25 px) in Saira Light on `.answer`'s 820 px. */
const LINE_CHARS = 65;

/** Characters the box's lines hold at the mockup's size. */
export const FULL_SIZE_CHARS = ANSWER_LINES * LINE_CHARS;

/** The answer's size: the mockup's, or smaller for a long answer. */
export type AnswerSize = "full" | "compact";

/**
 * The size for an answer of `words`, a word with `line` opening a new line,
 * with `receipts` lines under it, which take their room in the same box.
 */
export function answerSize(words: readonly { text: string; line?: boolean }[], receipts = 0): AnswerSize {
  let chars = receipts * LINE_CHARS;
  for (const [i, word] of words.entries()) {
    // A space between two words, or a whole line before a line break.
    if (i > 0) chars += word.line ? LINE_CHARS : 1;
    chars += word.text.length;
    // Decided: the rest of a long answer is not read.
    if (chars > FULL_SIZE_CHARS) return "compact";
  }
  return "full";
}
