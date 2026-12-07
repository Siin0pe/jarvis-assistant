// How large the full screen writes an answer (JAR-185). The mockup writes
// it at 25 px on two lines of 820 px; a longer answer is written smaller,
// three lines and a half then shown, so more of it reads without
// scrolling. The size follows the words received: it changes once, when
// they pass what two lines hold, the text easing to its new size.

/** Characters the mockup's two lines at 25 px hold, Saira Light on 820 px. */
export const FULL_SIZE_CHARS = 130;

/** What a line break uses up: the rest of its line, counted as a whole one. */
const LINE_CHARS = FULL_SIZE_CHARS / 2;

/** The answer's size: the mockup's, or smaller for a long answer. */
export type AnswerSize = "full" | "compact";

/** The size for an answer of `words`, a word with `line` opening a new line. */
export function answerSize(words: readonly { text: string; line?: boolean }[]): AnswerSize {
  let chars = 0;
  words.forEach((word, i) => {
    // A space between two words, or a whole line before a line break.
    if (i > 0) chars += word.line ? LINE_CHARS : 1;
    chars += word.text.length;
  });
  return chars > FULL_SIZE_CHARS ? "compact" : "full";
}
