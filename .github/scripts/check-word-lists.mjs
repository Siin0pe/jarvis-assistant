// Fails when a word is added to a list Jarvis understands a sentence with: the
// model decides what a sentence means (docs/rules/code.md, « No new word list
// reads a sentence »).
//
// Such words live in the language modules (ADR-0175, point 8): `fr.rs`, `en.rs`
// or a folder of that name, under `crates/jarvis-core`, `jarvis-voice`,
// `jarvis-protocol` and `plugins/`. `NAMED` adds the modules that hold some
// outside a language. There every string literal that reads as words is an
// entry, in a list or not, so a `matches!` or a `==` counts too. In the other
// modules of these trees, an array may hold no word with an accent or an
// elision. Texts (a capital letter), technical names (`_`, `/`, `:`),
// attributes and `#[cfg(test)]` items are not entries.
//
// `EXCEPTIONS` gives the number of entries each file held when the check came:
// one more fails with each entry's file and line, one fewer makes the exception
// stale (ADR-0041). The numbers can only go down.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { excluded, maskNonCode, stripTestCode } from "./check-core-names.mjs";
import { EXCEPTIONS } from "./check-word-lists/exceptions.mjs";

export { EXCEPTIONS };

/** The source trees the rule covers. */
const ZONES = /^(?:crates\/jarvis-(?:core|voice|protocol)|plugins\/[^/]+)\/src\//;

/** The modules that hold words Jarvis reads, outside any language module. */
export const NAMED = [
  "crates/jarvis-protocol/src/spoken_name.rs",
  "crates/jarvis-protocol/src/stop_words.rs",
  "crates/jarvis-voice/src/reading/regnal.rs",
];

/** `Lang::ALL`, as the protocol writes it for the HUD. */
const LANGUAGES_FIXTURE = "crates/jarvis-shell/src/lib/protocol/fixtures/languages.json";

/** Words as speech is written: small letters, with the signs a phrase or a template takes. */
const WORDS = /^[\p{Ll}\p{M}\d \u00a0\u202f'’.,;?!…%°{}-]*\p{Ll}[\p{Ll}\p{M}\d \u00a0\u202f'’.,;?!…%°{}-]*$/u;

/** A French accented letter, or an elision (« l' », « j'ai »): a French word wherever it is. */
const FRENCH = /[àâäçéèêëîïôöùûüÿœæ]|(?<![\p{L}])(?:[cdjlmnst]|qu)['’]/u;

/** Whether `path` is read: a Rust source of a zone, outside tests. */
function read(path) {
  return path.endsWith(".rs") && ZONES.test(path) && !excluded(path);
}

/** Whether `path` is a language module: `fr.rs`, `fr_x.rs` or under `fr/`. */
export function isLanguageModule(path, languages) {
  const parts = path.split("/");
  const file = parts.pop().replace(/\.rs$/, "");
  return languages.some(
    (code) => file === code || file.startsWith(`${code}_`) || parts.includes(code),
  );
}

/** Where each attribute of `masked` starts and ends: its strings are lint reasons and schema texts. */
function attributeRanges(masked) {
  const ranges = [];
  for (const match of masked.matchAll(/#!?\[/g)) {
    let depth = 0;
    for (let index = match.index + match[0].length - 1; index < masked.length; index++) {
      if (masked[index] === "[") depth++;
      else if (masked[index] === "]" && --depth === 0) {
        ranges.push([match.index, index]);
        break;
      }
    }
  }
  return ranges;
}

/** The text a non-raw literal stands for: `d\u{2019}` is « d’ ». */
function unescaped(text) {
  return text.replace(
    /\\(?:u\{([0-9a-fA-F_]+)\}|x([0-7][0-9a-fA-F])|\r?\n\s*|([\s\S]))/g,
    (escape, unicode, ascii, char) => {
      const hex = unicode?.replaceAll("_", "") ?? ascii;
      if (hex !== undefined) {
        const code = Number.parseInt(hex, 16);
        return code <= 0x10ffff ? String.fromCodePoint(code) : escape;
      }
      if (char === undefined) return ""; // a line continuation
      // A line break, a tab and a NUL are no part of a word.
      return "nrt0".includes(char) ? "\n" : char;
    },
  );
}

/** The string literals of `source` outside tests and attributes, with their line and array depth. */
function literals(source) {
  const found = [];
  const code = stripTestCode(source);
  const masked = maskNonCode(code, (start, text) => found.push({ start, text }));
  const attributes = attributeRanges(masked);
  let index = 0;
  let line = 1;
  let depth = 0;
  return found
    .map(({ start, text }) => {
      for (; index < start; index++) {
        if (masked[index] === "\n" || code[index] === "\n") line++;
        if (masked[index] === "[") depth++;
        else if (masked[index] === "]") depth--;
      }
      const raw = /^(?:b|c)?r/.test(code.slice(start, start + 2));
      return { start, text: raw ? text : unescaped(text), line, listed: depth > 0 };
    })
    .filter(({ start }) => !attributes.some(([from, to]) => start > from && start < to));
}

/** The entries `source` holds at `path`, each with its line. */
export function entriesIn(path, source, languages) {
  if (!read(path)) return [];
  const language = isLanguageModule(path, languages) || NAMED.includes(path);
  return literals(source)
    .filter(({ text, listed }) => WORDS.test(text) && (language || (listed && FRENCH.test(text))))
    .map(({ text, line }) => ({ path, line, word: text }));
}

/**
 * What is wrong with `files` (`[{ path, source }]`) given `exceptions`: each
 * entry of a file that holds more than allowed, and each exception whose number
 * is above what its file holds.
 */
export function problems(files, languages, exceptions = EXCEPTIONS) {
  const found = [];
  const held = new Map();
  for (const { path, source } of files) {
    const entries = entriesIn(path, source, languages);
    held.set(path, entries.length);
    const allowed = exceptions[path] ?? 0;
    if (entries.length <= allowed) continue;
    // Every entry is given: the number alone does not tell the added one apart.
    for (const { line, word } of entries) {
      found.push(
        `${path}:${line}: « ${word} » (${entries.length} words in this file, ${allowed} allowed): ` +
          "no new word list reads a sentence, the model decides (docs/rules/code.md)",
      );
    }
  }
  for (const [path, allowed] of Object.entries(exceptions)) {
    const count = held.get(path) ?? 0;
    if (count >= allowed) continue;
    found.push(
      count === 0
        ? `EXCEPTIONS: ${path} holds no word any more: remove the entry`
        : `EXCEPTIONS: ${path} holds ${count} words, not ${allowed}: lower the number`,
    );
  }
  return found;
}

/** The tracked and new files of the repository that the check reads. */
function sources() {
  const listed = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "crates", "plugins"],
    { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  return [...new Set(listed.split("\0"))].filter(read).flatMap((path) => {
    try {
      return [{ path, source: readFileSync(path, "utf8") }];
    } catch (error) {
      if (error.code === "ENOENT") return []; // deleted, not yet staged
      throw error;
    }
  });
}

function main() {
  const languages = JSON.parse(readFileSync(LANGUAGES_FIXTURE, "utf8")).map(
    (entry) => entry.code ?? entry,
  );
  const found = problems(sources(), languages);
  if (found.length === 0) return;
  console.error(found.join("\n"));
  process.exitCode = 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
