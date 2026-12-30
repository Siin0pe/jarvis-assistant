import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { entriesIn, isLanguageModule, problems } from "./check-word-lists.mjs";

const LANGUAGES = ["fr", "en"];
const FR = "crates/jarvis-core/src/foo/fr.rs";
const OTHER = "crates/jarvis-core/src/foo.rs";

const words = (path, source) => entriesIn(path, source, LANGUAGES).map((entry) => entry.word);

test("an added word fails with its file and line", () => {
  const source = 'pub const WORDS: &[&str] = &[\n    "merci",\n    "salut",\n];\n';
  const found = problems([{ path: FR, source }], LANGUAGES, { [FR]: 1 });
  assert.equal(found.length, 2);
  assert.match(found[1], /^crates\/jarvis-core\/src\/foo\/fr\.rs:3: « salut » \(2 words in this file, 1 allowed\)/);
});

test("the number of a file can only go down", () => {
  const source = 'const WORDS: &[&str] = &["merci"];\n';
  assert.deepEqual(problems([{ path: FR, source }], LANGUAGES, { [FR]: 1 }), []);
  assert.match(problems([{ path: FR, source }], LANGUAGES, { [FR]: 2 })[0], /holds 1 words, not 2: lower/);
  assert.match(problems([], LANGUAGES, { [FR]: 2 })[0], /holds no word any more: remove/);
});

test("a language module is read in a list, a match and a comparison", () => {
  const source = `
fn takes_back(word: &str, next: &str) -> bool {
    matches!(word, "stop" | "no") || next == "never mind"
}
const PAIRS: &[(&str, &str)] = &[("don't {}", "j'ai ")];
`;
  assert.deepEqual(words(FR, source), ["stop", "no", "never mind", "don't {}", "j'ai "]);
});

test("an escape or a punctuation mark does not hide a word", () => {
  const source = String.raw`
const WORDS: &[&str] = &["d\u{2019}", "j\'ai", "nouveau ?", "oui, merci", "salut!", "rendez-\
    vous"];
const RAW: &str = r"a\u{62}";
`;
  assert.deepEqual(words(FR, source), ["d’", "j'ai", "nouveau ?", "oui, merci", "salut!", "rendez-vous"]);
});

test("a sign beside a word does not hide it", () => {
  const source = 'const WORDS: &[&str] = &["% de", "°c", "salut…", "merci;", "oui\\u{a0}?"];\n';
  assert.deepEqual(words(FR, source), ["% de", "°c", "salut…", "merci;", "oui\u00a0?"]);
});

test("a unit symbol is not a French word", () => {
  assert.deepEqual(words(OTHER, 'const UNITS: &[&str] = &["µg", "µs", "nᵉ"];\n'), []);
});

test("texts, technical names, attributes, comments and tests are not words", () => {
  const source = `
// "comment"
#[expect(dead_code, reason = "kept for the rule")]
const PROMPT: &str = "French. Tutoie l'utilisateur";
const NAMES: &[&str] = &["draft_id", "files.read/x", "jarvis::stop", "HOME", "%", "{}"];
#[cfg(test)]
mod tests {
    const SAID: &str = "merci";
}
`;
  assert.deepEqual(words(FR, source), []);
});

test("another module holds no French word in an array", () => {
  const source = `
const WORDS: &[&str] = &["png", "body", "arrête", "l'", "don't"];
const ALONE: &str = "répète";
`;
  assert.deepEqual(words(OTHER, source), ["arrête", "l'"]);
});

test("only the Rust sources of the four trees are read", () => {
  const source = 'const WORDS: &[&str] = &["merci"];\n';
  assert.deepEqual(words("plugins/foo/src/fr.rs", source), ["merci"]);
  assert.deepEqual(words("crates/jarvis-protocol/src/stop_words.rs", source), ["merci"]);
  assert.deepEqual(words("crates/jarvis-voice/src/reading/regnal.rs", source), ["merci"]);
  assert.deepEqual(words("crates/jarvis-shell/src-tauri/src/foo/fr.rs", source), []);
  assert.deepEqual(words("crates/jarvis-core/src/foo/tests/fr.rs", source), []);
});

test("a language module is a file or a folder of a language", () => {
  for (const path of ["a/fr.rs", "a/en_units.rs", "a/fr/verbs.rs"]) {
    assert.ok(isLanguageModule(path, LANGUAGES), path);
  }
  for (const path of ["a/french.rs", "a/entry.rs", "a/words.rs"]) {
    assert.ok(!isLanguageModule(path, LANGUAGES), path);
  }
});

test("the CI and the local CI run the check", () => {
  for (const path of [".github/workflows/ci.yml", ".github/scripts/local-ci.mjs"]) {
    assert.match(readFileSync(path, "utf8"), /check-word-lists\.mjs/, path);
  }
});
