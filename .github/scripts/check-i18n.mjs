// Fails when a Fluent catalogue lacks a message that another language has,
// when two languages use different variables for one message, when a
// component lacks a language declared in `Lang`, or when a catalogue is
// malformed. The catalogue layout is one `texts/<lang>.ftl` folder per
// component, and the languages come from the protocol's generated
// `Lang` fixture (`protocol/fixtures/languages.json`, ADR-0248).
// It also fails when a Rust file that holds a per-language entry (a `fr` rule
// module or a `Lang::Fr` arm) is missing from the guide to add a language.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { posix } from "node:path";
import { fileURLToPath } from "node:url";

/** The language every catalogue has and the fallback of a missing message. */
export const FALLBACK = "en";

/** The languages of `Lang`, written next to the HUD's protocol bindings. */
export const LANGUAGES_FILE = "crates/jarvis-shell/src/lib/protocol/fixtures/languages.json";

/** The guide that lists what a new language adds. */
export const GUIDE_FILE = "docs/add-a-language.md";

const LANGUAGE_ENTRY = /^\s*(?:pub(?:\([a-z]+\))? )?mod fr;|Lang::Fr\s*=>/m;
const TEST_PATH = /(?:^|\/)tests?(?:\/|\.rs$)|_tests?\.rs$/;
const CATALOGUE_PATH = /(?:^|\/)texts\/([a-z]{2})\.ftl$/;
const MESSAGE_ID = /^(-?[A-Za-z][A-Za-z0-9_-]*)\s*=/;
const ATTRIBUTE = /^\s+\.([A-Za-z][A-Za-z0-9_-]*)\s*=/;

/**
 * The variables a Fluent pattern reads: `$name` inside a placeable, never
 * one inside a string literal or plain text. Also reports unbalanced
 * braces, quotes and placeables left open.
 */
export function scanPattern(pattern) {
  const variables = new Set();
  const problems = [];
  let depth = 0;
  let quoted = false;
  let escaped = false;
  for (let index = 0; index < pattern.length; index += 1) {
    const char = pattern[index];
    if (depth === 0) {
      if (char === "{") depth = 1;
      else if (char === "}") problems.push("closing brace without a placeable");
      continue;
    }
    if (quoted) {
      if (escaped) escaped = false;
      else if (char === "\\") escaped = true;
      else if (char === '"') quoted = false;
      continue;
    }
    if (char === '"') {
      quoted = true;
      continue;
    }
    if (char === "{") {
      depth += 1;
      continue;
    }
    if (char === "}") {
      depth -= 1;
      continue;
    }
    if (char === "$" && /[A-Za-z]/.test(pattern[index + 1] ?? "")) {
      let end = index + 2;
      while (end < pattern.length && /[A-Za-z0-9_-]/.test(pattern[end])) end += 1;
      variables.add(pattern.slice(index + 1, end));
      index = end - 1;
    }
  }
  if (quoted) problems.push("unclosed string literal");
  if (depth !== 0) problems.push("unclosed placeable");
  return { variables, problems };
}

/**
 * Reads one catalogue source into its entries: each message id and each
 * `message.attribute` maps to its set of variables.
 */
export function parseCatalogue(source, path = "<catalogue>") {
  const problems = [];
  const entries = new Map();
  const declared = new Set();
  let current = null;
  let target = null;

  const finishPattern = (key, chunks) => {
    const scanned = scanPattern(chunks.join("\n"));
    for (const problem of scanned.problems) problems.push(`${path}: ${key}: ${problem}`);
    entries.set(key, scanned.variables);
  };
  const finishEntry = () => {
    if (current === null) return;
    finishPattern(current.id, current.value);
    for (const [name, chunks] of current.attributes) finishPattern(`${current.id}.${name}`, chunks);
    current = null;
    target = null;
  };

  source.split(/\r?\n/).forEach((line, index) => {
    const lineNumber = index + 1;
    // Only a first-column `#` is a comment: an indented one is text to Fluent.
    if (line.trim() === "" || line.startsWith("#")) return;
    if (!/^\s/.test(line)) {
      // A multiline placeable may close its brace at the start of a line.
      if (current !== null && line.startsWith("}")) {
        target.push(line);
        return;
      }
      const match = MESSAGE_ID.exec(line);
      if (match === null) {
        problems.push(`${path}:${lineNumber}: expected a message id or a comment`);
        return;
      }
      finishEntry();
      const id = match[1];
      if (declared.has(id)) problems.push(`${path}:${lineNumber}: repeated message id ${id}`);
      declared.add(id);
      current = { id, value: [], attributes: new Map() };
      target = current.value;
      const rest = line.slice(match[0].length);
      if (rest.length > 0) target.push(rest);
      return;
    }
    if (current === null) {
      problems.push(`${path}:${lineNumber}: indented line outside a message`);
      return;
    }
    const attribute = ATTRIBUTE.exec(line);
    if (attribute !== null) {
      const name = attribute[1];
      if (current.attributes.has(name)) {
        problems.push(`${path}:${lineNumber}: repeated attribute ${name}`);
      }
      const chunks = [];
      current.attributes.set(name, chunks);
      target = chunks;
      const rest = line.slice(attribute[0].length);
      if (rest.length > 0) target.push(rest);
      return;
    }
    target.push(line);
  });
  finishEntry();
  return { entries, problems };
}

/** The sorted `$name` variables of `variables`, as text for a message. */
function variablesText(variables) {
  return [...variables]
    .sort()
    .map((name) => `$${name}`)
    .join(", ");
}

/**
 * What is wrong with the catalogue files: `files` maps a repository path to
 * its source and `languages` lists the codes `Lang` declares.
 */
export function checkCatalogues(files, languages) {
  const found = [];
  if (!Array.isArray(languages) || languages.length === 0) {
    return ["the languages of Lang could not be read"];
  }
  if (!languages.includes(FALLBACK)) {
    found.push(`Lang does not declare the fallback language ${FALLBACK}`);
  }
  const groups = new Map();
  for (const [path, source] of files) {
    const match = CATALOGUE_PATH.exec(path);
    if (match === null) {
      found.push(`${path}: a catalogue must sit in texts/<lang>.ftl`);
      continue;
    }
    const code = match[1];
    const directory = posix.dirname(path);
    if (!groups.has(directory)) groups.set(directory, new Map());
    groups.get(directory).set(code, { path, source });
    if (!languages.includes(code)) {
      found.push(`${path}: language ${code} is not declared in Lang (${languages.join(", ")})`);
    }
  }
  if (groups.size === 0) {
    found.push("no Fluent catalogue found under texts/");
    return found;
  }
  for (const [directory, byLanguage] of groups) {
    for (const language of languages) {
      if (!byLanguage.has(language)) {
        found.push(`${directory}/${language}.ftl is missing for the language ${language} of Lang`);
      }
    }
    const english = byLanguage.get(FALLBACK);
    if (english === undefined) continue;
    const parsed = new Map();
    for (const [language, { path, source }] of byLanguage) {
      const result = parseCatalogue(source, path);
      found.push(...result.problems);
      parsed.set(language, { path, entries: result.entries });
    }
    const reference = parsed.get(FALLBACK);
    if (reference === undefined) continue;
    for (const [language, { path, entries }] of parsed) {
      if (language === FALLBACK) continue;
      for (const [key, variables] of reference.entries) {
        const other = entries.get(key);
        if (other === undefined) {
          found.push(`${path}: missing ${key}, present in ${reference.path}`);
          continue;
        }
        const expected = variablesText(variables);
        const actual = variablesText(other);
        if (expected !== actual) {
          found.push(
            `${path}: ${key} takes ${actual || "no variable"}, ${reference.path} takes ${expected || "no variable"}`,
          );
        }
      }
      for (const key of entries.keys()) {
        if (!reference.entries.has(key)) {
          found.push(`${path}: ${key} is not in ${reference.path}`);
        }
      }
    }
  }
  return found;
}

/**
 * The files of `sources` (repository path to Rust source) that hold a
 * per-language entry and that `guide` does not name between backticks.
 */
export function checkGuide(sources, guide) {
  return [...sources]
    .filter(([path, source]) => !TEST_PATH.test(path) && LANGUAGE_ENTRY.test(source))
    .filter(([path]) => !guide.includes(`\`${path}\``))
    .map(([path]) => `${GUIDE_FILE}: ${path} holds a per-language entry and is not listed`);
}

/** Reads the language codes from the generated `Lang` fixture. */
function readLanguages() {
  const parsed = JSON.parse(readFileSync(LANGUAGES_FILE, "utf8"));
  if (!Array.isArray(parsed) || parsed.length === 0 || !parsed.every((code) => typeof code === "string")) {
    throw new Error(`${LANGUAGES_FILE}: expected a non-empty array of language codes`);
  }
  return parsed;
}

function tracked(...patterns) {
  return execFileSync("git", ["ls-files", "-z", "--", ...patterns], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0);
}

function main() {
  const files = new Map();
  for (const path of tracked("*.ftl")) files.set(path, readFileSync(path, "utf8"));
  const sources = new Map();
  for (const path of tracked("crates/*.rs", "plugins/*.rs")) sources.set(path, readFileSync(path, "utf8"));
  const found = [
    ...checkCatalogues(files, readLanguages()),
    ...checkGuide(sources, readFileSync(GUIDE_FILE, "utf8")),
  ];
  if (found.length > 0) {
    for (const problem of found) console.error(problem);
    process.exit(1);
  }
  const components = new Set([...files.keys()].map((path) => posix.dirname(path)));
  console.log(`${files.size} catalogues in ${components.size} components, every language aligned`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
