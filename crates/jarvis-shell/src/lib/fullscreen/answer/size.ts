// How large the full screen writes an answer (JAR-185). The mockup writes
// it at 25 px on lines of 820 px, and the box holds three of them
// (JAR-221); a longer answer is written smaller, so more of it reads
// without scrolling and the box never grows over the footer. The size
// follows the words received: it changes once, when they pass what three
// lines hold, the text easing to its new size.

/** Characters one line holds: `--text-answer` (25 px) in Saira Light on `.answer`'s 820 px. */
const LINE_CHARS = 65;

/** Characters the box's three lines hold at the mockup's size. Change them, change this. */
export const FULL_SIZE_CHARS = 3 * LINE_CHARS;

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
