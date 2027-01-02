// Checks the British spelling of the repository's English prose with codespell:
// Markdown outside code, comments and the English catalogues. Code keeps the
// spelling of its APIs (`color`, `serialize`), so it is not read.
//
// codespell has no American to British dictionary: the words are in
// check-spelling/british.txt.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { execGit } from "./ci-changes.mjs";

const WORDS = fileURLToPath(new URL("./check-spelling/british.txt", import.meta.url));

const INSTALL = "python -m pip install --require-hashes -r .github/scripts/check-spelling/requirements.txt";

// Third-party code, which keeps its authors' spelling.
const NOT_OURS = /^vendor\//;

const COMMENTED = /(\.(rs|ts|js|mjs|svelte|css|toml|yml|yaml|py|sh|ps1|nsh)|^\.githooks\/[^.]+)$/;

// A comment that opens its line, with its marker. `#` and `;` are comments in
// some languages only: elsewhere they open a CSS selector or a private field.
const COMMENT_LINE = /^\s*(\/\/[/!]?|\/\*+|\*(?=\s|\/|$)|<!--)/;
const HASH_LANGUAGE = /(\.(toml|yml|yaml|py|sh|ps1|nsh)|^\.githooks\/[^.]+)$/;
const HASH_LINE = /^\s*#(?![![])/;
const NSIS_LINE = /^\s*[;#]/;

// A comment left open at the end of its line. Only one that opens its line: a
// marker inside a string would turn the code below into prose.
const BLOCKS = [
  { open: /^\s*\/\*/, close: "*/" },
  { open: /^\s*<!--/, close: "-->" },
];

function commentMarker(path) {
  if (path.endsWith(".nsh")) return NSIS_LINE;
  return HASH_LANGUAGE.test(path) ? HASH_LINE : COMMENT_LINE;
}

// A `//` comment after code; `https://` has no space before its slashes.
const TRAILING_COMMENT = /\s\/\/\s.*$/;

// A proper name keeps its spelling: "MIT License", "Trust Center".
const TITLE = /(?:\b[A-Z][\w.-]*,? )+(?:License|Center)\b/g;

// What prose quotes from code: inline code, link targets, Fluent variables, and
// names joined by punctuation (`a.color`, `--color`, `color()`).
const CODE_IN_PROSE = [TITLE, /\bLICENSE\b/g, /`[^`]*`/g, /\]\([^)]*\)/g, /<[^>\s][^>]*>/g, /\{[^}]*\}/g, /\S*(?:\w[_./\\:=(-]\w|--\w|\w\()\S*/g];

// codespell reads "word's" as one word, which no entry of the list matches.
const POSSESSIVE = /['’]s\b/g;

function blankCode(line) {
  return CODE_IN_PROSE.reduce((text, pattern) => text.replace(pattern, " "), line).replace(POSSESSIVE, "");
}

/**
 * The prose of the file at `path`, line for line (a line without prose is
 * empty), or `null` for a file that holds none.
 */
export function prose(path, text) {
  if (NOT_OURS.test(path)) return null;
  const lines = text.split(/\r?\n/);
  if (path.endsWith(".md")) {
    let fenced = false;
    return lines.map((line) => {
      if (/^\s*(```|~~~)/.test(line)) {
        fenced = !fenced;
        return "";
      }
      return fenced ? "" : blankCode(line);
    });
  }
  // The identifier of a Fluent message is code.
  if (path.endsWith("en.ftl")) return lines.map((line) => blankCode(line.replace(/^\s*\.?[\w-]+\s*=/, "")));
  if (!COMMENTED.test(path)) return null;
  const marker = commentMarker(path);
  let closing = null;
  let fenced = false;
  return lines.map((line) => {
    const starts = closing !== null || marker.test(line);
    let kept = "";
    if (starts) kept = line.replace(marker, "");
    else kept = TRAILING_COMMENT.exec(line)?.[0] ?? "";
    closing ??= BLOCKS.find((block) => block.open.test(line))?.close ?? null;
    if (closing !== null && line.includes(closing)) closing = null;
    // A doc comment's code block is code.
    if (/^\s*```/.test(kept)) {
      fenced = !fenced;
      return "";
    }
    if (!starts) fenced = false;
    return fenced ? "" : blankCode(kept);
  });
}

function main() {
  const root = process.cwd();
  const paths = execGit(["ls-files", "-z"], { cwd: root }).split("\0").filter(Boolean);
  const copy = mkdtempSync(join(tmpdir(), "spelling-"));
  try {
    for (const path of paths) {
      // The word list holds the American forms on purpose.
      const lines = path.startsWith(".github/scripts/check-spelling/british") ? null : prose(path, readSource(join(root, path)));
      if (lines === null || lines.every((line) => line.trim() === "")) continue;
      mkdirSync(dirname(join(copy, path)), { recursive: true });
      writeFileSync(join(copy, path), lines.join("\n"));
    }
    const result = spawnSync("codespell", ["--dictionary", WORDS, "--check-hidden", "."], { cwd: copy, encoding: "utf8" });
    if (result.error?.code === "ENOENT") {
      console.error(`codespell is missing; install it with \`${INSTALL}\``);
      process.exit(1);
    }
    if (result.status !== 0) {
      process.stderr.write(`${result.stdout}${result.stderr}`);
      process.exit(1);
    }
    console.log("the English prose is spelled the British way");
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}

// A submodule or a deleted file still listed has no text to read.
function readSource(path) {
  try {
    return readFileSync(path, "utf8");
  } catch (error) {
    if (error.code === "ENOENT" || error.code === "EISDIR") return "";
    throw error;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}
