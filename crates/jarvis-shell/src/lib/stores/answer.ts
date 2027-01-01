// A turn's answer as words, put together from its `turn.delta`s as they
// arrive. The model streams tokens, not words: a delta may end in
// the middle of a word, so the next one finishes it. Each word keeps the
// time its first piece arrived, for the full screen to write it word by
// word, and where it ends in the text, for an answer read aloud to show as
// far as the voice reads it (`speech.sentence`). Built once, added to at
// each delta: never split again from the whole text.

import MarkdownIt from "markdown-it";
import type { Token } from "markdown-it";

/** One word of the answer. */
export interface AnswerWord {
  /** The word, as the model wrote it: Markdown marks included (`shownWord` hides them). */
  text: string;
  /** `tsMs` of the delta that brought its first piece. */
  atMs: number;
  /** A line break comes before it. */
  line: boolean;
  /** A blank line comes before it. */
  gap?: boolean;
  /** Where it ends in the answer's text, in UTF-16 code units, as `speech.sentence` counts. */
  end: number;
}

/** How far the voice reads an answer it speaks. */
export interface Voiced {
  /** Where each sentence the voice started ends, with when it started, in order. */
  reached: { end: number; atMs: number }[];
  /** From when the rest shows as it comes: the voice reads no more of it. `null` while it does. */
  freeAtMs: number | null;
}

/** The words of an answer so far. */
export interface Answer {
  /** Its words, in order. */
  words: AnswerWord[];
  /** The last word may go on: no space came after it yet. */
  open: boolean;
  /** A line break came after the last word, for the next one. */
  breakPending: boolean;
  /** A blank line did. */
  gapPending?: boolean;
  /** The length of its text, in UTF-16 code units. */
  length: number;
  /** Read aloud: its words wait for the voice. `null`: they show as they come. */
  voiced: Voiced | null;
}

/** An answer with no word yet; `voiced` when the voice reads it. */
export function emptyAnswer(voiced = false): Answer {
  return {
    words: [],
    open: false,
    breakPending: false,
    length: 0,
    voiced: voiced ? { reached: [], freeAtMs: null } : null,
  };
}

/** The voice starts a sentence of the answer that ends at `end`, at `atMs`. */
export function reach(answer: Answer, end: number, atMs: number): void {
  const voiced = answer.voiced;
  if (voiced === null) return;
  const last = voiced.reached.at(-1);
  if (last === undefined || end > last.end) voiced.reached.push({ end, atMs });
}

/** The voice reads no more of the answer: from `atMs`, the rest shows as it comes. */
export function free(answer: Answer, atMs: number): void {
  if (answer.voiced !== null && answer.voiced.freeAtMs === null) answer.voiced.freeAtMs = atMs;
}

/** Adds the text of one delta, arrived at `atMs`. */
export function addDelta(answer: Answer, text: string, atMs: number): void {
  for (const [piece, space] of text.matchAll(/(\s+)|\S+/g)) {
    answer.length += piece.length;
    if (space !== undefined) {
      answer.open = false;
      // A break before the first word is the model's leading blank line.
      if (piece.includes("\n") && answer.words.length > 0) {
        if (answer.breakPending || piece.indexOf("\n") !== piece.lastIndexOf("\n")) answer.gapPending = true;
        answer.breakPending = true;
      }
      continue;
    }
    const last = answer.words.at(-1);
    if (answer.open && last !== undefined) {
      last.text += piece;
      last.end = answer.length;
    } else {
      const word: AnswerWord = { text: piece, atMs, line: answer.breakPending, end: answer.length };
      if (answer.gapPending) word.gap = true;
      answer.words.push(word);
      answer.breakPending = false;
      answer.gapPending = false;
    }
    answer.open = true;
  }
}

// CommonMark with GFM tables and strikethrough, as the voice's parser reads
// it. Raw HTML is tokenized and shown as written; the renderer is never called.
// A word arrives alone, often from a path or from code, so three rules are
// off: a backslash is a Windows path's (`\.ssh`), `&amp;` is shown as written,
// and `[a]:b` is a word, not a link's definition.
const markdown = new MarkdownIt({ html: true }).disable(["escape", "entity", "reference"]);
// Only an address makes a link: `handlers[name](event)` is code.
markdown.validateLink = (url) => /^(https?|mailto):/i.test(url);

/** A word of letters and its punctuation, which no Markdown rule reads: not worth a parse. */
const PLAIN_WORD = /^[\p{L}'’]+[.,;:!?]?$/u;
/** What a product's mark follows and precedes: `2*3`, `f(x)*y`. */
const BEFORE_INSIDE_WORD = /[\p{L}\p{N})\]]$/u;
const AFTER_INSIDE_WORD = /^[\p{L}\p{N}]/u;

/** The marks a word leaves at its edge when the word that closes them is still to come. */
const OPEN_MARKS = new Set(["*", "`"]);
const TRAILING_PUNCTUATION = new Set([".", ",", ":", ";", "!", "?", ")", "»", '"', "'"]);

/** Plain text of the tokens markdown-it read; no HTML tag is ever written. */
function plainText(tokens: Token[]): string {
  let out = "";
  const kept = new Set<Token>();
  for (const [at, token] of tokens.entries()) {
    switch (token.type) {
      case "inline":
        out += plainText(token.children ?? []);
        break;
      case "text":
      case "code_inline":
      case "html_inline":
      case "image":
      case "fence":
      case "code_block":
      case "html_block":
        out += token.content;
        break;
      case "softbreak":
      case "hardbreak":
        out += "\n";
        break;
      // `info` is an ordered item's number as written (`08.`), empty for a bullet.
      case "list_item_open":
        out += token.info + token.markup;
        break;
      // Alone, `>` is as likely « greater than » as a quote: it stays.
      case "blockquote_open":
        out += token.markup;
        break;
      // Underscores are a file's name (`__init__.py`), and a pair of marks that
      // both stand inside a word is a product (`2*3*4`): they stay. A pair with
      // one mark at an edge is emphasis (`**API**s`).
      case "em_open":
      case "strong_open": {
        const end = tokens.findIndex((t, i) => i > at && t.level === token.level && t.nesting === -1);
        const close = tokens[end];
        if (close && (token.markup.startsWith("_") || (insideWord(tokens, at) && insideWord(tokens, end)))) {
          kept.add(close);
          out += token.markup;
        }
        break;
      }
      case "em_close":
      case "strong_close":
        if (kept.has(token)) out += token.markup;
        break;
      default:
        break;
    }
  }
  return out;
}

/** Whether the mark at `at` stands inside a word, read from the text around it. */
function insideWord(tokens: Token[], at: number): boolean {
  const before = tokens.slice(0, at).reverse().find((token) => token.content !== "")?.content;
  const after = tokens.slice(at + 1).find((token) => token.content !== "")?.content;
  return BEFORE_INSIDE_WORD.test(before ?? "") && AFTER_INSIDE_WORD.test(after ?? "");
}

/** Drops the emphasis or code marks a word leaves unclosed at its edges, before trailing punctuation too. */
function trimOpenMarks(text: string): string {
  let start = 0;
  while (start < text.length && OPEN_MARKS.has(text.charAt(start))) start++;
  let suffix = text.length;
  while (suffix > start && TRAILING_PUNCTUATION.has(text.charAt(suffix - 1))) suffix--;
  let end = suffix;
  while (end > start && OPEN_MARKS.has(text.charAt(end - 1))) end--;
  return text.slice(start, end) + text.slice(suffix);
}

/**
 * A word as the full screen shows it: the model's Markdown read by
 * markdown-it and turned into plain text. Emphasis, links, code, headings
 * and rules lose their marks; a list's `-` or `1.`, a `>`, underscores and
 * the marks inside a word stay, as written. A link, a strikethrough or a code
 * span of several words stays as written too: each word is read alone. HTML
 * stays text, never markup. A word arrives alone, so marks the next word
 * closes are trimmed at its edges (`**un`, `essai**.` show `un`, `essai.`).
 * The voice strips marks in its own way, in the core (`SpeechFilter`).
 */
export function shownWord(text: string): string {
  if (PLAIN_WORD.test(text)) return text;
  return trimOpenMarks(plainText(markdown.parse(text, {})));
}

/** A whole answer as the HUD shows it: each word through `shownWord`, its spaces and line breaks kept. */
export function shownText(text: string): string {
  return text.replace(/\S+/g, shownWord);
}

