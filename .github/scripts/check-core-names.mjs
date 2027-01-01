// Fails when the core, the protocol or the HUD names a provider or a plugin
// (crates/jarvis-core/AGENTS.md, « The core holds no business features »:
// features go in a plugin under `plugins/`). The provider names are those of
// `PROVIDERS`; the plugin identifiers are read from
// `plugins/*/jarvis-plugin.toml`, so a new plugin folder is covered without a
// second list. Tests, fixtures, mocks, demos and generated protocol bindings
// are not read.
//
// An exception of `EXCEPTIONS` gives the exact count of one name in one file:
// fewer occurrences make it stale, and an occurrence past the count fails with
// its file and line (ADR-0250). The list can only shrink.

import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { EXCEPTIONS, PROVIDERS } from "./check-core-names/names.mjs";

export { EXCEPTIONS, PROVIDERS };

/** The source trees the rule covers. */
export const ZONES = [
  "crates/jarvis-core/src/",
  "crates/jarvis-protocol/src/",
  "crates/jarvis-shell/src/",
];

/** Folders left out: generated protocol bindings and the HUD's demo data. */
export const EXCLUDED = [
  "crates/jarvis-shell/src/lib/protocol/",
  "crates/jarvis-shell/src/lib/demo/",
];

/** The code and the text catalogues (`.ftl`) of a zone. */
const SOURCE_EXTENSIONS = /\.(?:rs|ts|js|mjs|svelte|css|json|ftl)$/;

/** Whether `path` is read: a source file of a zone outside tests, fixtures and generated bindings. */
export function excluded(path) {
  if (!SOURCE_EXTENSIONS.test(path)) return true;
  if (EXCLUDED.some((folder) => path.startsWith(folder))) return true;
  const parts = path.split("/");
  if (parts.some((part) => ["tests", "test", "fixtures", "fixture", "mock"].includes(part))) return true;
  const file = parts.at(-1);
  return (
    file === "test_support.rs" ||
    file === "mock.rs" ||
    file === "fixtures.rs" ||
    file === "fixtures.ts" ||
    /(?:^|_)tests?\.rs$/.test(file) ||
    /\.test\./.test(file)
  );
}

/** The most a nested comment or attribute may go before the source is refused. */
const MAX_NESTING = 1024;

/**
 * `source` with every comment and string literal replaced by spaces, its line
 * breaks kept, so indices in the result are indices in the source. `onString`
 * is given each string literal's start and the text between its quotes.
 */
export function maskNonCode(source, onString = () => {}) {
  const out = source.split("");
  const length = source.length;
  const blank = (from, to) => {
    for (let index = from; index < to; index++) {
      if (out[index] !== "\n") out[index] = " ";
    }
  };
  let index = 0;
  while (index < length) {
    const char = source[index];
    const next = source[index + 1];
    if (char === "/" && next === "/") {
      let end = index + 2;
      while (end < length && source[end] !== "\n") end++;
      blank(index, end);
      index = end;
      continue;
    }
    if (char === "/" && next === "*") {
      let depth = 1;
      let end = index + 2;
      while (end < length && depth > 0) {
        if (source[end] === "/" && source[end + 1] === "*") {
          depth++;
          end += 2;
        } else if (source[end] === "*" && source[end + 1] === "/") {
          depth--;
          end += 2;
        } else {
          end++;
        }
      }
      blank(index, end);
      index = end;
      continue;
    }
    const raw = /^(?:b|c)?r(#*)"/.exec(source.slice(index));
    if (raw !== null && (index === 0 || !/[A-Za-z0-9_]/.test(source[index - 1]))) {
      const terminator = `"${raw[1]}`;
      const start = index;
      const end = source.indexOf(terminator, index + raw[0].length);
      const stop = end === -1 ? length : end + terminator.length;
      onString(start, source.slice(start + raw[0].length, end === -1 ? length : end));
      blank(start, stop);
      index = stop;
      continue;
    }
    if (char === '"' || ((char === "b" || char === "c") && next === '"')) {
      const start = index;
      const from = char === '"' ? index + 1 : index + 2;
      let end = from;
      let closed = false;
      while (end < length) {
        if (source[end] === "\\") {
          end += 2;
          continue;
        }
        if (source[end] === '"') {
          closed = true;
          end++;
          break;
        }
        end++;
      }
      onString(start, source.slice(from, closed ? end - 1 : end));
      blank(start, end);
      index = end;
      continue;
    }
    if (char === "'") {
      const literal = /^'(?:\\(?:[nrt0\\'"x]|u\{[0-9a-fA-F_]+\}|.)|[^\\'])'/.exec(source.slice(index));
      if (literal !== null) {
        blank(index, index + literal[0].length);
        index += literal[0].length;
        continue;
      }
    }
    index++;
  }
  return out.join("");
}

/** The index of the `close` that matches the `open` at `from`, or -1. */
function matching(text, from, open, close) {
  let depth = 0;
  for (let index = from; index < text.length; index++) {
    if (text[index] === open) {
      depth++;
      if (depth > MAX_NESTING) return -1;
    } else if (text[index] === close) {
      depth--;
      if (depth === 0) return index;
    }
  }
  return -1;
}

/** The keywords that start an item or a statement, whose commas do not end it. */
const ITEM =
  /^(?:pub(?:\s*\([^)]*\))?\s+)?(?:(?:async|unsafe|default)\s+)*(?:fn|mod|struct|enum|union|impl|trait|type|use|static|const|let|extern|macro_rules)\b(?!\s*:(?!:))/;

/**
 * The end of what an attribute gates from `start` in `masked`, or -1: an item
 * ends at its block or `;`; a field, variant, parameter or arm also at its `,`
 * or at what closes its holder.
 */
function itemEnd(masked, start) {
  const item = ITEM.test(masked.slice(start, start + 80));
  let parens = 0;
  let brackets = 0;
  for (let index = start; index < masked.length; index++) {
    const char = masked[index];
    if (char === "(") parens++;
    else if (char === ")") {
      if (!item && parens === 0) return index;
      parens--;
    } else if (char === "[") brackets++;
    else if (char === "]") {
      if (!item && brackets === 0) return index;
      brackets--;
    }
    else if (parens === 0 && brackets === 0) {
      if (char === "{") {
        const close = matching(masked, index, "{", "}");
        return close === -1 ? -1 : close + 1;
      }
      if (char === ";") return index + 1;
      if (!item && (char === "," || char === "}")) return index;
    }
  }
  return -1;
}

/** The comma-separated terms of a `cfg` list, outside nested parentheses. */
function terms(list) {
  const found = [];
  let depth = 0;
  let from = 0;
  for (let index = 0; index < list.length; index++) {
    if (list[index] === "(") depth++;
    else if (list[index] === ")") depth--;
    else if (list[index] === "," && depth === 0) {
      found.push(list.slice(from, index));
      from = index + 1;
    }
  }
  found.push(list.slice(from));
  return found;
}

/** Whether a `cfg` predicate holds only in a test build: `test`, or an `all` with such a term. */
function requiresTest(predicate) {
  const text = predicate.trim();
  if (text === "test") return true;
  const all = /^all\s*\(([\s\S]*)\)$/.exec(text);
  return all !== null && terms(all[1]).some(requiresTest);
}

/** The ranges of what a `cfg` gates out of every build but a test one. */
function cfgTestRanges(source) {
  const masked = maskNonCode(source);
  const ranges = [];
  const regex = /#\s*\[\s*cfg\s*\(/g;
  let match;
  while ((match = regex.exec(masked)) !== null) {
    const open = masked.indexOf("(", match.index);
    const close = matching(masked, open, "(", ")");
    if (close === -1) continue;
    if (!requiresTest(masked.slice(open + 1, close))) continue;
    let after = close + 1;
    while (after < masked.length && /\s/.test(masked[after])) after++;
    if (masked[after] !== "]") continue;
    let start = after + 1;
    for (;;) {
      while (start < masked.length && /\s/.test(masked[start])) start++;
      if (!(masked[start] === "#" && /^\s*\[/.test(masked.slice(start + 1, start + 8)))) break;
      const bracket = masked.indexOf("[", start);
      const end = matching(masked, bracket, "[", "]");
      if (end === -1) break;
      start = end + 1;
    }
    const end = itemEnd(masked, start);
    if (end !== -1) ranges.push([match.index, end]);
  }
  return ranges;
}

/** `source` with everything a `#[cfg(test)]` or `#[cfg(all(test, …))]` gates blanked. */
export function stripTestCode(source) {
  const ranges = cfgTestRanges(source);
  if (ranges.length === 0) return source;
  const chars = source.split("");
  for (const [from, to] of ranges) {
    for (let index = from; index < to; index++) {
      if (chars[index] !== "\n") chars[index] = " ";
    }
  }
  return chars.join("");
}

/** `term` as a regex source that matches either case, without changing the lookarounds. */
function eitherCase(term) {
  return [...term]
    .map((char) => {
      if (/[a-z]/.test(char)) return `[${char}${char.toUpperCase()}]`;
      if (/[A-Z]/.test(char)) return `[${char.toLowerCase()}${char}]`;
      return char.replace(/[.*+?^${}()|[\]\\-]/g, "\\$&");
    })
    .join("");
}

/** A provider name as a regex source: `open-meteo` also reads `open_meteo` and `OpenMeteo`. */
function providerPattern(name) {
  return name.split("-").map(eitherCase).join("[-_]?");
}

/** What `match` is looked up by: a provider's name without its separators. */
function spelling(kind, match) {
  const lower = match.toLowerCase();
  return kind === "providers" ? lower.replace(/[-_]/g, "") : lower;
}

/** The provider and plugin identifier patterns of `names`. */
export function nameMatchers({ providers = PROVIDERS, pluginIds = [] } = {}) {
  const sorted = (list) => [...new Set(list)].sort((a, b) => b.length - a.length);
  const providerList = sorted(providers);
  const pluginList = sorted(pluginIds);
  return {
    providers:
      providerList.length === 0
        ? null
        : new RegExp(
            // A name starts a word, or a camel-case part (`connectGmail`, `MSGoogle`).
            `(?:(?<![A-Za-z])|(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z]))(?:${providerList.map(providerPattern).join("|")})(?![a-z])`,
            "g",
          ),
    plugins:
      pluginList.length === 0
        ? null
        : new RegExp(
            `(?<![A-Za-z0-9_.-])(?:${pluginList.map(eitherCase).join("|")})(?![A-Za-z0-9_-])`,
            "g",
          ),
  };
}

/** The forbidden names `source` holds at `path`, each with its line and kind. */
export function occurrencesIn(path, source, names = { providers: PROVIDERS, pluginIds: [] }) {
  if (excluded(path)) return [];
  const text = path.endsWith(".rs") ? stripTestCode(source) : source;
  const matchers = nameMatchers(names);
  const canonical = {
    providers: new Map(names.providers.map((name) => [spelling("providers", name), name])),
    plugins: new Map(names.pluginIds.map((name) => [spelling("plugins", name), name])),
  };
  const occurrences = [];
  text.split("\n").forEach((line, index) => {
    for (const kind of ["providers", "plugins"]) {
      const regex = matchers[kind];
      if (regex === null) continue;
      regex.lastIndex = 0;
      let match;
      while ((match = regex.exec(line)) !== null) {
        const name = canonical[kind].get(spelling(kind, match[0]));
        if (name === undefined) continue;
        occurrences.push({
          path,
          line: index + 1,
          name,
          kind: kind === "providers" ? "provider" : "plugin",
        });
      }
    }
  });
  return occurrences.sort((a, b) => a.line - b.line || a.name.localeCompare(b.name));
}

/** The plugin identifiers read from the manifests under `root` (`plugins/`). */
export function pluginIds(root = "plugins") {
  const folders = readdirSync(root, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
  return folders.map((folder) => {
    const manifest = readFileSync(join(root, folder, "jarvis-plugin.toml"), "utf8");
    let inPlugin = false;
    for (const line of manifest.split(/\r?\n/)) {
      if (/^\s*\[/.test(line)) {
        inPlugin = /^\[plugin\]\s*$/.test(line.trim());
        continue;
      }
      const id = /^\s*id\s*=\s*"([^"]+)"/.exec(line);
      if (inPlugin && id !== null) return id[1];
    }
    throw new Error(`${root}/${folder}/jarvis-plugin.toml: no [plugin] id`);
  });
}

/**
 * What is wrong with `files` (`[{ path, source }]`) given `exceptions` and
 * the forbidden `names`: each occurrence past its exception, with its file
 * and line, and each exception whose count no longer matches.
 */
export function problems(
  files,
  exceptions = EXCEPTIONS,
  names = { providers: PROVIDERS, pluginIds: [] },
) {
  const found = [];
  const occurrences = files.flatMap(({ path, source }) => occurrencesIn(path, source, names));
  const actual = new Map();
  for (const occurrence of occurrences) {
    const key = `${occurrence.name}\t${occurrence.path}`;
    actual.set(key, (actual.get(key) ?? 0) + 1);
  }
  const allowed = new Map();
  for (const group of exceptions) {
    for (const [path, count] of Object.entries(group.files)) {
      const key = `${group.name}\t${path}`;
      allowed.set(key, (allowed.get(key) ?? 0) + count);
    }
  }
  const known = new Set([...names.providers, ...names.pluginIds]);
  // Past its count, every line of the name is given: nothing tells the added one apart.
  for (const occurrence of occurrences) {
    const key = `${occurrence.name}\t${occurrence.path}`;
    const count = allowed.get(key) ?? 0;
    if (actual.get(key) <= count) continue;
    const what = occurrence.kind === "provider" ? "provider name" : "plugin identifier";
    found.push(
      `${occurrence.path}:${occurrence.line}: ${what} \`${occurrence.name}\` in the core, the protocol or the HUD ` +
        `(${actual.get(key)} in this file, ${count} allowed): ` +
        "keep it in its plugin (crates/jarvis-core/AGENTS.md, « The core holds no business features »)",
    );
  }
  for (const group of exceptions) {
    if (!known.has(group.name)) {
      found.push(`EXCEPTIONS: ${group.name} is no provider name nor plugin identifier: remove the entry`);
      continue;
    }
    if (Object.keys(group.files).length === 0) {
      found.push(`EXCEPTIONS: ${group.name} has no file entry: remove the entry`);
      continue;
    }
    for (const [path, count] of Object.entries(group.files)) {
      const remaining = actual.get(`${group.name}\t${path}`) ?? 0;
      if (remaining === 0) {
        found.push(`${path}: listed in EXCEPTIONS ${count} times for ${group.name} but no occurrence remains: remove the entry`);
      } else if (remaining < count) {
        found.push(
          `${path}: listed in EXCEPTIONS ${count} times for ${group.name} but ${remaining} remain: lower the entry to ${remaining}`,
        );
      }
    }
  }
  return found;
}

/** The tracked source files of the three zones this check reads. */
export function trackedSourceFiles() {
  return execFileSync("git", ["ls-files", "-z", "--", ...ZONES], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0 && !excluded(path));
}

function main() {
  const pluginList = pluginIds();
  const files = trackedSourceFiles().map((path) => ({ path, source: readFileSync(path, "utf8") }));
  const found = problems(files, EXCEPTIONS, { providers: PROVIDERS, pluginIds: pluginList });
  if (found.length > 0) {
    for (const message of found) console.error(message);
    process.exitCode = 1;
    return;
  }
  const names = { providers: PROVIDERS, pluginIds: pluginList };
  const total = files.reduce((sum, file) => sum + occurrencesIn(file.path, file.source, names).length, 0);
  console.log(
    `${files.length} source files, ${total} provider or plugin names, ` +
      `${EXCEPTIONS.length} names allowed by EXCEPTIONS`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
