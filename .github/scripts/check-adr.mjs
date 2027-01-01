// Keeps the decision records few, short and correctly cited (docs/AGENTS.md,
// « Change an ADR in place »; ADR-0250):
//
// - `docs/decisions/` holds at most `MAX_DECISIONS` files besides its index;
// - each of them has at most `MAX_WORDS` words, counted as `wc -w` does;
// - no two of them share a number;
// - every number cited anywhere in the repository is the number of one of them.
//
// What a decision says is not judged. There is no list of exceptions.

import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The most decision records the folder may hold. */
export const MAX_DECISIONS = 20;

/** The most words a decision record may have. */
export const MAX_WORDS = 250;

const FOLDER = "docs/decisions/";
const INDEX = `${FOLDER}README.md`;

/**
 * A citation of a decision: « ADR-N », also written with a space, and the
 * four-digit numbers a list or a range adds to it.
 */
const CITATION = /\bADRs?[- ](\d+(?:(?:,? (?:and|or|to|et|ou|à) | ?[/,&–-] ?)(?:ADR[- ])?0\d{3}\b)*)/g;

/** The number a decision's file name gives it, or `undefined`. */
function numberOf(path) {
  return /^ADR-(\d+)[^/]*\.md$/.exec(path.slice(FOLDER.length))?.[1];
}

/** The words of `text`: what white space separates. */
export function wordCount(text) {
  return text.split(/\s+/).filter((word) => word.length > 0).length;
}

/** What is wrong with the decisions and their citations. `files` maps a repository path to its text. */
export function decisionProblems(files) {
  const found = [];
  const decisions = [...files.keys()].filter((path) => path.startsWith(FOLDER) && path !== INDEX).sort();
  const numbers = new Map();

  decisions.forEach((path, index) => {
    if (index >= MAX_DECISIONS) {
      found.push(`${path}: decision ${index + 1}, at most ${MAX_DECISIONS}: merge two`);
    }
    const words = wordCount(files.get(path));
    if (words > MAX_WORDS) found.push(`${path}: ${words} words, at most ${MAX_WORDS}: shorten it`);
    const number = numberOf(path);
    if (number !== undefined) numbers.set(number, [...(numbers.get(number) ?? []), path]);
  });

  for (const [number, paths] of numbers) {
    if (paths.length > 1) {
      found.push(`ADR-${number} is the number of ${paths.length} decisions (${paths.join(", ")}): renumber the ones merged last`);
    }
  }

  for (const [path, text] of files) {
    text.split("\n").forEach((line, index) => {
      for (const [, cited] of line.matchAll(CITATION)) {
        for (const number of cited.match(/\d+/g)) {
          if (!numbers.has(number)) found.push(`${path}:${index + 1}: ADR-${number} is cited and does not exist`);
        }
      }
    });
  }
  return found;
}

/**
 * The files git tracks or would add, by path. A file holding a NUL byte is binary
 * and is left out, except in the decisions folder, where every file is one.
 */
function repositoryFiles() {
  const paths = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  }).split("\0");
  const files = new Map();
  for (const path of paths) {
    if (path.length === 0 || !statSync(path, { throwIfNoEntry: false })?.isFile()) continue;
    const text = readFileSync(path, "utf8");
    if (path.startsWith(FOLDER) || !text.includes("\0")) files.set(path, text);
  }
  return files;
}

function main() {
  const found = decisionProblems(repositoryFiles());
  if (found.length > 0) {
    for (const problem of found) console.error(problem);
    process.exit(1);
  }
  console.log(
    `at most ${MAX_DECISIONS} decisions of at most ${MAX_WORDS} words, no number twice, every cited number exists`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
