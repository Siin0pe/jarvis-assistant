// A turn's answer as words, put together from its `turn.delta`s as they
// arrive. The model streams tokens, not words: a delta may end in
// the middle of a word, so the next one finishes it. Each word keeps the
// time its first piece arrived, for the full screen to write it word by
// word. Built once, added to at each delta: never split again from the
// whole text.

/** One word of the answer. */
export interface AnswerWord {
  /** The word, as the model wrote it: Markdown marks included (`shownWord` hides them). */
  text: string;
  /** `tsMs` of the delta that brought its first piece. */
  atMs: number;
  /** A line break comes before it. */
  line: boolean;
}

/** The words of an answer so far. */
export interface Answer {
  /** Its words, in order. */
  words: AnswerWord[];
  /** The last word may go on: no space came after it yet. */
  open: boolean;
  /** A line break came after the last word, for the next one. */
  breakPending: boolean;
}

/** An answer with no word yet. */
export function emptyAnswer(): Answer {
  return { words: [], open: false, breakPending: false };
}

/** Adds the text of one delta, arrived at `atMs`. */
export function addDelta(answer: Answer, text: string, atMs: number): void {
  for (const [piece, space] of text.matchAll(/(\s+)|\S+/g)) {
    if (space !== undefined) {
      answer.open = false;
      // A break before the first word is the model's leading blank line.
      if (piece.includes("\n") && answer.words.length > 0) answer.breakPending = true;
      continue;
    }
    const last = answer.words.at(-1);
    if (answer.open && last !== undefined) {
      last.text += piece;
    } else {
      answer.words.push({ text: piece, atMs, line: answer.breakPending });
      answer.breakPending = false;
    }
    answer.open = true;
  }
}

/**
 * A word as the full screen shows it: the model's Markdown marks hidden
 * (JAR-317). Emphasis and inline code marks at the word's edges go, before a
 * trailing punctuation too (`**Risotto**:` shows `Risotto:`); a heading's `#`
 * and a rule (`---`) show nothing. A list's `-` or `1.` stays: it reads as
 * written. Still plain text, never HTML. The voice drops the same marks in
 * the core (`SpeechFilter`).
 */
export function shownWord(text: string): string {
  if (/^#{1,6}$/.test(text) || /^([-*_])\1{2,}$/.test(text)) return "";
  return text.replace(/^[*`]+/, "").replace(/[*`]+(?=[.,:;!?)»"']*$)/, "");
}

/** A whole answer as the HUD shows it: each word through `shownWord`, its spaces and line breaks kept. */
export function shownText(text: string): string {
  return text.replace(/\S+/g, shownWord);
}

