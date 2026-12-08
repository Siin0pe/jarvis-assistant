// How large the full screen writes an answer (JAR-185). The mockup writes
// it at 25 px on two lines of 820 px; a longer answer is written smaller,
// about three lines in the same box, so more of it reads without
// scrolling and the box never grows over the footer. The size follows the words received: it changes once, when
// they pass what two lines hold, the text easing to its new size.

/**
 * Characters the mockup's two lines hold: `--text-answer` (25 px) in Saira
 * Light on `.answer`'s 820 px. Change them, change this.
 */
export const FULL_SIZE_CHARS = 130;

/** What a line break uses up: the rest of its line, counted as a whole one. */
const LINE_CHARS = FULL_SIZE_CHARS / 2;

/** The answer's size: the mockup's, or smaller for a long answer. */
export type AnswerSize = "full" | "compact";

/** The size for an answer of `words`, a word with `line` opening a new line. */
export function answerSize(words: readonly { text: string; line?: boolean }[]): AnswerSize {
  let chars = 0;
  for (const [i, word] of words.entries()) {
    // A space between two words, or a whole line before a line break.
    if (i > 0) chars += word.line ? LINE_CHARS : 1;
    chars += word.text.length;
    // Decided: the rest of a long answer is not read.
    if (chars > FULL_SIZE_CHARS) return "compact";
  }
  return "full";
}
