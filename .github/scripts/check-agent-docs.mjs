// Keeps the files that agents read short, paired and free of duplicates
// (AGENTS.md, « Where the rules are »; ADR-0250):
//
// - every rule file stays within its byte ceiling in `MAX_BYTES`, set at the
//   file's size, lowered as the file shrinks and moved to the new size when
//   rules move between files, and the root `AGENTS.md` stays under
//   `ROOT_MAX_BYTES` bytes: it is loaded in every session;
// - the root index cites every `AGENTS.md` below the root;
// - a bullet stays within `MAX_BULLET_CHARS` characters;
// - the root and its parent folders' `AGENTS.md` files plus a folder's own
//   file stay within `CHAIN_MAX_BYTES`, Codex's document limit;
// - every repository path cited between backticks exists: a path with a code
//   or document extension, a path starting with a repository folder, or a
//   directory; it resolves from the repository root, from the rule file's
//   folder, or as the end of a tracked path. An example name starts with
//   `foo` or `x` (`foo.rs`, `foo/bar.rs`, `x/windows.rs`) and a file written
//   at run time is not put between backticks;
// - every `AGENTS.md` below the root has, beside it, a `CLAUDE.md` that holds
//   `@AGENTS.md` and nothing else, so Claude Code reads the same rules;
// - no rule is written twice: a rule is a bullet that opens with a bold title,
//   and a title found in two places (or twice in one file) fails the check;
//   a bullet without a title is caught only when copied whole;
// - every relative link of these files points at a file that exists, and
//   every reference to a heading or rule by its title (the file's name, then
//   the title between guillemets) names one that exists;
// - every `node` file/glob and every `npm` script cited in the `## Commands`
//   code block of `AGENTS.md` exists (and the block itself must be present).
//
// There is no list of exceptions: a duplicate is merged, or one of the two
// rules is made specific, never listed.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { posix } from "node:path";
import { fileURLToPath } from "node:url";

import { readNpmManifests } from "./support/npm-workspaces.mjs";

/** The most bytes the root `AGENTS.md` may weigh. */
export const ROOT_MAX_BYTES = 6 * 1024;

/** The most characters a bullet of a rule file may have. */
export const MAX_BULLET_CHARS = 500;

/** The most bytes an `AGENTS.md` chain (root, parent folders, the file) may weigh. */
export const CHAIN_MAX_BYTES = 32 * 1024;

/**
 * The most bytes each rule file may weigh (ADR-0250): each ceiling is set to
 * the file's size and lowered as the file shrinks; moving rules between files
 * sets the receiving file's ceiling to its new size.
 */
export const MAX_BYTES = new Map([
  [".github/AGENTS.md", 9495],
  ["AGENTS.md", ROOT_MAX_BYTES],
  ["crates/jarvis-bench/AGENTS.md", 3352],
  ["crates/jarvis-core/AGENTS.md", 16072],
  ["crates/jarvis-model/AGENTS.md", 573],
  ["crates/jarvis-models/AGENTS.md", 1111],
  ["crates/jarvis-plugins/AGENTS.md", 1684],
  ["crates/jarvis-process/AGENTS.md", 3184],
  ["crates/jarvis-protocol/AGENTS.md", 1614],
  ["crates/jarvis-shell/AGENTS.md", 1515],
  ["crates/jarvis-shell/src-tauri/AGENTS.md", 7020],
  ["crates/jarvis-shell/src/AGENTS.md", 14164],
  ["crates/jarvis-storage/AGENTS.md", 5436],
  ["crates/jarvis-voice/AGENTS.md", 9923],
  ["docs/AGENTS.md", 3694],
  ["docs/rules/agent-work.md", 6513],
  ["docs/rules/code.md", 14644],
  ["docs/rules/concurrency.md", 9058],
  ["docs/rules/dependencies.md", 3865],
  ["docs/rules/numbers.md", 28281],
  ["docs/rules/security.md", 5124],
  ["docs/rules/tests.md", 10772],
  ["plugins/AGENTS.md", 5064],
]);

/** A bullet without a bold title this long, found twice, is a copied rule. */
export const MIN_COPY = 40;

/** The extensions a cited file path may end with. */
const PATH_EXTENSION = /\.(rs|ts|svelte|mjs|js|json|toml|md|css|lock|txt|py|sh|ps1|nsh|yaml|yml|snap|html|svg|png|wav)$/i;

/** A path cited from the repository root rather than as a module name. */
const PATH_ROOT = /^(?:\.github|\.claude|crates|docs|plugins|tests|vendor)\//;

/** Whether a backticked token is a repository path the check verifies. */
export function citedPath(token) {
  if (/^[-/]/.test(token) || /[*<>{}[\]"'`=$@…\\]/.test(token)) return null;
  const clean = token.split("#")[0].replace(/[.,;:)]+$/, "");
  if (clean.length === 0 || /^(?:foo|x)(?:\/|\.)/.test(clean)) return null;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(clean)) return null;
  const directory = clean.endsWith("/");
  if (!PATH_EXTENSION.test(clean) && !PATH_ROOT.test(clean) && !(directory && clean.includes("/"))) return null;
  return clean;
}

/** The directories that hold the files `allFiles`, each with a trailing slash. */
function directoriesOf(allFiles) {
  const dirs = new Set();
  for (const file of allFiles) {
    let dir = posix.dirname(file);
    while (dir !== "." && dir !== "/") {
      dirs.add(`${dir}/`);
      dir = posix.dirname(dir);
    }
  }
  return dirs;
}

/** The text of a `CLAUDE.md` that imports the `AGENTS.md` beside it. */
export const IMPORT_LINE = "@AGENTS.md";

/** Every file of the rules: the root, the per-folder ones and the theme files. */
export function isRuleFile(path) {
  return path === "AGENTS.md" || path.endsWith("/AGENTS.md") || /^docs\/rules\/[^/]+\.md$/.test(path);
}

/** The bold title that opens a rule (`- **title**: …`), or `null`. */
export function ruleTitle(line) {
  const match = /^\s*(?:-|\d+\.)\s+\*\*(.+?)\*\*/.exec(line);
  return match === null ? null : match[1].trim();
}

/** The number of lines of `text`, a last line without `\n` included. */
export function lineCount(text) {
  if (text.length === 0) return 0;
  const breaks = text.split("\n").length - 1;
  return text.endsWith("\n") ? breaks : breaks + 1;
}

/** What is wrong with the root file `text`. */
export function rootProblems(text, max = ROOT_MAX_BYTES) {
  const bytes = Buffer.byteLength(text, "utf8");
  return bytes <= max ? [] : [`AGENTS.md: ${bytes} bytes, it must stay at or below ${max}: move rules into a zone or theme file`];
}

/** What is wrong with the rule files `files` against their byte ceilings `maxBytes`. */
export function budgetProblems(files, maxBytes = MAX_BYTES) {
  const found = [];
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    const limit = maxBytes.get(path);
    if (limit === undefined) {
      found.push(`${path}: no byte ceiling in MAX_BYTES: add one no larger than its size`);
      continue;
    }
    const size = Buffer.byteLength(text, "utf8");
    if (size > limit) found.push(`${path}: ${size} bytes, past its ceiling of ${limit}: shorten it`);
  }
  for (const path of maxBytes.keys()) {
    if (!files.has(path) || !isRuleFile(path)) {
      found.push(`${path}: listed in MAX_BYTES but no rule file: remove the entry`);
    }
  }
  return found;
}

/**
 * What is wrong with the byte size of each `AGENTS.md` chain: the root, the
 * `AGENTS.md` of each parent folder and the file itself. `files` maps a path
 * to its text.
 */
export function chainProblems(files, max = CHAIN_MAX_BYTES) {
  const found = [];
  for (const [path, text] of files) {
    if (path !== "AGENTS.md" && !path.endsWith("/AGENTS.md")) continue;
    const chain = [];
    const parts = path.split("/");
    for (let count = 1; count <= parts.length; count += 1) {
      const candidate = count === 1 ? "AGENTS.md" : [...parts.slice(0, count - 1), "AGENTS.md"].join("/");
      if (files.has(candidate)) chain.push(candidate);
    }
    const bytes = chain.reduce((sum, file) => sum + Buffer.byteLength(files.get(file), "utf8"), 0);
    if (bytes > max) {
      found.push(`${path}: its chain (${chain.join(", ")}) weighs ${bytes} bytes, past ${max}: split or shorten it`);
    }
  }
  return found;
}

/** The bullets of the rule files `files` that run past `max` characters. */
export function bulletProblems(files, max = MAX_BULLET_CHARS) {
  const found = [];
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    let fenced = false;
    text.split("\n").forEach((line, index) => {
      if (line.startsWith("```")) {
        fenced = !fenced;
        return;
      }
      if (fenced || !/^\s*(?:-|\d+\.)\s/.test(line)) return;
      const length = [...line].length;
      if (length > max) found.push(`${path}:${index + 1}: bullet of ${length} characters, past ${max}: shorten it`);
    });
  }
  return found;
}

/** The paths cited between backticks in the rule file `path` that do not exist. */
export function pathProblems(path, text, { allFiles }) {
  const found = [];
  const dirs = directoriesOf(allFiles);
  const dir = posix.dirname(path);
  const resolved = (clean) => {
    const relative = clean.replace(/^\.\//, "");
    const bare = relative.replace(/\/+$/, "");
    if (bare.length === 0) return true;
    // Against the tracked files only: a build output on disk is absent from a fresh checkout.
    if (dir !== ".") {
      const local = posix.normalize(posix.join(dir, bare));
      if (allFiles.includes(local) || dirs.has(`${local}/`)) return true;
    }
    const suffix = `/${bare}`;
    if (allFiles.some((file) => file === bare || file.endsWith(suffix))) return true;
    if (dirs.has(`${bare}/`) || [...dirs].some((candidate) => candidate.endsWith(`${suffix}/`))) return true;
    return false;
  };
  let fenced = false;
  text.split("\n").forEach((line, index) => {
    if (line.startsWith("```")) {
      fenced = !fenced;
      return;
    }
    if (fenced) return;
    for (const match of line.matchAll(/`([^`\n]+)`/g)) {
      for (const raw of match[1].split(/\s+/)) {
        const clean = citedPath(raw);
        if (clean !== null && !resolved(clean)) {
          found.push(`${path}:${index + 1}: cited path ${raw} does not exist`);
        }
      }
    }
  });
  return found;
}

/** The `AGENTS.md` files below the root that the root index does not cite. */
export function indexProblems(rootText, files) {
  const found = [];
  const linked = new Set();
  for (const match of rootText.matchAll(/\]\(([^)\s#]+\.md)/g)) {
    linked.add(posix.normalize(match[1]));
  }
  for (const path of files.keys()) {
    if (path.endsWith("/AGENTS.md") && !linked.has(path)) found.push(`AGENTS.md: index does not cite ${path}`);
  }
  return found;
}

/** What is wrong with the pairing of `AGENTS.md` and `CLAUDE.md` files. `files` maps a path to its text. */
export function pairingProblems(files) {
  const found = [];
  for (const path of [...files.keys()].sort()) {
    if (path === "AGENTS.md" || !path.endsWith("/AGENTS.md")) continue;
    const claude = `${path.slice(0, -"AGENTS.md".length)}CLAUDE.md`;
    if (!files.has(claude)) {
      found.push(`${path}: no ${claude} beside it, which must hold \`${IMPORT_LINE}\``);
    } else if (files.get(claude).trim() !== IMPORT_LINE) {
      found.push(`${claude}: must hold \`${IMPORT_LINE}\` and nothing else`);
    }
  }
  for (const path of [...files.keys()].sort()) {
    if (!path.endsWith("/CLAUDE.md")) continue;
    const agents = `${path.slice(0, -"CLAUDE.md".length)}AGENTS.md`;
    if (!files.has(agents)) found.push(`${path}: no ${agents} beside it to import`);
  }
  return found;
}

/** The rules written twice in the rule files `files` (path → text). */
export function duplicateProblems(files) {
  const places = new Map();
  const add = (key, place) => places.set(key, [...(places.get(key) ?? []), place]);
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    let fenced = false;
    text.split("\n").forEach((line, index) => {
      if (line.startsWith("```")) fenced = !fenced;
      if (fenced) return;
      const place = `${path}:${index + 1}`;
      const title = ruleTitle(line);
      if (title !== null) add(title.toLowerCase(), place);
      // A bullet without a bold title is a rule too: it is caught when copied whole.
      else if (/^\s*(?:-|\d+\.)\s/.test(line) && line.trim().length >= MIN_COPY) add(`line:${line.trim().toLowerCase()}`, place);
    });
  }
  return [...places.entries()]
    .filter(([, where]) => where.length > 1)
    .map(([key, where]) => `rule « ${key.startsWith("line:") ? `${key.slice(5, 70)}…` : key} » is written ${where.length} times (${where.join(", ")}): keep one`);
}

/** The decision numbers that two files of `paths` share: a citation « ADR-0239 » then names neither. */
export function decisionProblems(paths) {
  const places = new Map();
  for (const path of paths) {
    const number = /^docs\/decisions\/(ADR-\d+)-[^/]*\.md$/.exec(path)?.[1];
    if (number !== undefined) places.set(number, [...(places.get(number) ?? []), path]);
  }
  return [...places]
    .filter(([, where]) => where.length > 1)
    .map(([number, where]) => `${number} is the number of ${where.length} decisions (${where.join(", ")}): renumber the ones merged last`);
}

/** The relative links of `text` that point at a file missing from `exists`. */
export function brokenLinks(path, text, exists) {
  const found = [];
  const base = posix.dirname(path);
  let fenced = false;
  text.split("\n").forEach((line, index) => {
    if (line.startsWith("```")) fenced = !fenced;
    if (fenced) return;
    for (const match of line.matchAll(/\]\(([^)\s]+)\)/g)) {
      const target = match[1];
      if (/^(https?:|mailto:|#)/.test(target) || target.includes("::")) continue;
      const file = posix.normalize(posix.join(base, target.split("#")[0]));
      if (!exists(file)) found.push(`${path}:${index + 1}: link to ${target} points at nothing`);
    }
  });
  return found;
}

/**
 * The references of `text` that name a rule file and a title between guillemets
 * whose title is not the start of a heading or a rule title of `known`.
 */
export function brokenReferences(path, text, known) {
  const found = [];
  text.split("\n").forEach((line, index) => {
    for (const match of line.matchAll(/(?:AGENTS|docs\/rules\/[a-z-]+)\.md[`']?s?,?\s*\(?«\s*([^»]+?)\s*»/g)) {
      const wanted = match[1].toLowerCase();
      if (![...known].some((title) => title.startsWith(wanted))) found.push(`${path}:${index + 1}: « ${match[1]} » names no heading or rule of the rule files`);
    }
  });
  return found;
}

/** The headings and rule titles (lower case) of the rule files. */
export function knownTitles(files) {
  const known = new Set();
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    for (const line of text.split("\n")) {
      const heading = /^#{1,6}\s+(.+?)\s*$/.exec(line);
      if (heading !== null) known.add(heading[1].toLowerCase());
      const title = ruleTitle(line);
      if (title !== null) known.add(title.toLowerCase());
    }
  }
  return known;
}

/** Splits a shell command line into tokens, stopping at an unquoted `#` comment. */
export function tokenizeCommand(line) {
  const tokens = [];
  let current = "";
  let inToken = false;
  let quote = null;

  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (quote !== null) {
      if (quote === '"' && ch === "\\" && i + 1 < line.length) {
        current += line[i + 1];
        i += 1;
      } else if (ch === quote) {
        quote = null;
      } else {
        current += ch;
      }
      continue;
    }
    if (ch === "#" && !inToken) break;
    if (/\s/.test(ch)) {
      if (inToken) {
        tokens.push(current);
        current = "";
        inToken = false;
      }
      continue;
    }
    if (ch === "'" || ch === '"') {
      quote = ch;
      inToken = true;
      continue;
    }
    current += ch;
    inToken = true;
  }
  if (inToken) tokens.push(current);
  return tokens;
}

/** Converts a POSIX glob (`**`, `*`, `?`) to a RegExp matching repo-relative paths. */
export function globToRegExp(pattern) {
  const clean = pattern.replace(/^\.\//, "");
  let body = "";
  for (let i = 0; i < clean.length; i += 1) {
    if (clean.startsWith("**/", i)) {
      body += "(?:.+/)?";
      i += 2;
    } else if (clean.startsWith("**", i)) {
      body += ".*";
      i += 1;
    } else if (clean[i] === "*") {
      body += "[^/]*";
    } else if (clean[i] === "?") {
      body += "[^/]";
    } else {
      body += clean[i].replace(/[.+^${}()|[\]\\]/g, "\\$&");
    }
  }
  return new RegExp(`^${body}$`);
}

function checkNodeCommand(tokens, place, exists, allFiles, found) {
  if (tokens.length < 2) {
    found.push(`${place}: node command is missing a script`);
    return;
  }
  if (tokens[1] === "--test") {
    const targets = [];
    let endOfFlags = false;
    for (const token of tokens.slice(2)) {
      if (!endOfFlags && token === "--") {
        endOfFlags = true;
        continue;
      }
      if (!endOfFlags && token.startsWith("-")) continue;
      targets.push(token);
    }
    if (targets.length === 0) {
      found.push(`${place}: node --test has no file or glob`);
      return;
    }
    for (const target of targets) {
      const clean = target.replace(/^\.\//, "");
      if (/[*?]/.test(clean)) {
        const regex = globToRegExp(clean);
        if (!allFiles.some((file) => regex.test(file))) {
          found.push(`${place}: node --test glob ${target} matches no file`);
        }
      } else if (!exists(posix.normalize(clean))) {
        found.push(`${place}: node --test target ${target} does not exist`);
      }
    }
    return;
  }
  const script = tokens.slice(1).find((token) => !token.startsWith("-"));
  if (script === undefined) {
    found.push(`${place}: node command is missing a script`);
    return;
  }
  const clean = posix.normalize(script.replace(/^\.\//, ""));
  if (!exists(clean)) {
    found.push(`${place}: node script ${script} does not exist`);
  }
}

function checkNpmCommand(tokens, place, npmPackages, found) {
  let workspace = null;
  const positional = [];
  for (let i = 1; i < tokens.length; i += 1) {
    const token = tokens[i];
    if (token === "--") break;
    if (token === "-w" || token === "--workspace") {
      if (i + 1 >= tokens.length) {
        found.push(`${place}: npm ${token} is missing a workspace name`);
        return;
      }
      workspace = tokens[i + 1];
      if (workspace.length === 0) {
        found.push(`${place}: npm ${token} is missing a workspace name`);
        return;
      }
      i += 1;
    } else if (token.startsWith("--workspace=")) {
      workspace = token.slice("--workspace=".length);
      if (workspace.length === 0) {
        found.push(`${place}: npm --workspace is missing a workspace name`);
        return;
      }
    } else if (token.startsWith("-w=")) {
      workspace = token.slice("-w=".length);
      if (workspace.length === 0) {
        found.push(`${place}: npm -w is missing a workspace name`);
        return;
      }
    } else if (!token.startsWith("-")) {
      positional.push(token);
    }
  }

  let script = null;
  if (positional[0] === "run" || positional[0] === "run-script") {
    if (positional[1] === undefined) {
      found.push(`${place}: npm run is missing a script name`);
      return;
    }
    script = positional[1];
  } else if (positional[0] === "test" || positional[0] === "t") {
    script = "test";
  } else if (positional[0] === "start" || positional[0] === "stop" || positional[0] === "restart") {
    script = positional[0];
  } else {
    return;
  }

  const pkg = npmPackages.get(workspace ?? "");
  if (pkg === undefined) {
    found.push(`${place}: npm workspace ${workspace ?? "(root)"} does not exist`);
    return;
  }
  if (!Object.hasOwn(pkg.scripts ?? {}, script)) {
    found.push(`${place}: npm script ${JSON.stringify(script)} does not exist in ${pkg.path}`);
  }
}

/**
 * Checks every `node` file/glob and `npm` script in the `## Commands` code
 * block of `AGENTS.md`. Fails if the section or its code block is missing.
 */
export function commandProblems(agentsText, { exists, npmPackages, allFiles = [] }) {
  const lines = agentsText.split(/\r?\n/);
  const headingIndex = lines.findIndex((line) => /^##\s+Commands\s*$/.test(line));
  if (headingIndex === -1) {
    return ["AGENTS.md: missing « ## Commands » section"];
  }

  let inFence = false;
  let foundFence = false;
  const entries = [];
  for (let i = headingIndex + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (!inFence && /^##\s/.test(line)) break;
    if (line.startsWith("```")) {
      if (!inFence) {
        inFence = true;
        foundFence = true;
      } else {
        inFence = false;
      }
      continue;
    }
    if (!inFence) continue;
    const tokens = tokenizeCommand(line);
    if (tokens.length > 0) entries.push({ lineNumber: i + 1, tokens });
  }

  if (!foundFence || inFence) {
    return ["AGENTS.md: missing or unclosed code block under « ## Commands »"];
  }
  if (entries.length === 0) {
    return ["AGENTS.md: empty code block under « ## Commands »"];
  }

  const found = [];
  for (const { lineNumber, tokens } of entries) {
    const place = `AGENTS.md:${lineNumber}`;
    if (tokens[0] === "node") {
      checkNodeCommand(tokens, place, exists, allFiles, found);
    } else if (tokens[0] === "npm") {
      checkNpmCommand(tokens, place, npmPackages, found);
    }
  }
  return found;
}

/** Loads the root and workspace `package.json` scripts into a lookup map. */
export function loadNpmPackages(repoRoot = ".") {
  const packages = new Map();
  for (const { dir, manifest } of readNpmManifests(repoRoot)) {
    const path = dir ? `${dir}/package.json` : "package.json";
    const entry = { path, scripts: manifest.scripts ?? {} };
    packages.set(dir, entry);
    if (dir && typeof manifest.name === "string" && manifest.name.length > 0) {
      packages.set(manifest.name, entry);
    }
  }
  return packages;
}

function tracked() {
  const paths = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0 && existsSync(path));
  return paths;
}

function main() {
  const all = tracked();
  const files = new Map();
  for (const path of all) {
    if (/(^|\/)(AGENTS|CLAUDE)\.md$/.test(path) || isRuleFile(path)) files.set(path, readFileSync(path, "utf8"));
  }
  if (!files.has("AGENTS.md")) {
    console.error("AGENTS.md: missing");
    process.exit(1);
  }
  const exists = (file) => existsSync(file);
  const known = knownTitles(files);
  const npmPackages = loadNpmPackages();
  const found = [
    ...rootProblems(files.get("AGENTS.md")),
    ...indexProblems(files.get("AGENTS.md"), files),
    ...budgetProblems(files),
    ...bulletProblems(files),
    ...chainProblems(files),
    ...pairingProblems(files),
    ...duplicateProblems(files),
    ...decisionProblems(all),
    ...commandProblems(files.get("AGENTS.md"), { exists, npmPackages, allFiles: all }),
  ];
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    found.push(
      ...brokenLinks(path, text, exists),
      ...brokenReferences(path, text, known),
      ...pathProblems(path, text, { allFiles: all }),
    );
  }
  // References from the other files of the repository (scripts, workflows, Rust, Svelte).
  for (const path of all) {
    if (files.has(path) || /^(vendor\/|docs\/decisions\/|package-lock\.json$)/.test(path)) continue;
    if (!/\.(mjs|rs|ts|svelte|toml|yml|md)$/.test(path)) continue;
    found.push(...brokenReferences(path, readFileSync(path, "utf8"), known));
  }
  if (found.length > 0) {
    for (const problem of found) console.error(problem);
    process.exit(1);
  }
  const rules = [...files].filter(([path]) => isRuleFile(path)).length;
  console.log(
    `${rules} rule files, the root at or below ${ROOT_MAX_BYTES} bytes, every rule file under its byte ceiling, ` +
      `every bullet under ${MAX_BULLET_CHARS} characters, every AGENTS.md chain under ${CHAIN_MAX_BYTES} bytes, ` +
      `paired, every cited path exists, no rule twice, no decision number twice`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
