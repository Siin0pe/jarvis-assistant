// How large the full screen writes an answer (JAR-185). The mockup writes
// it at 25 px on two lines of 820 px; a longer answer is written smaller,
// three lines then shown, so more of it reads without scrolling. The size
// is chosen on the words received, never on the words shown yet, so it
// does not change while the answer is being written out.

/** Characters the mockup's two lines at 25 px hold, Saira Light. */
export const FULL_SIZE_CHARS = 130;

/** The answer's size: the mockup's, or smaller for a long answer. */
export type AnswerSize = "full" | "compact";

/** The size for an answer of `words`. */
export function answerSize(words: readonly { text: string }[]): AnswerSize {
  let chars = 0;
  for (const word of words) {
    // A space between two words.
    chars += word.text.length + 1;
    if (chars > FULL_SIZE_CHARS) return "compact";
  }
  return "full";
}
