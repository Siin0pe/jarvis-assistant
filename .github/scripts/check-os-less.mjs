// Fails when a Rust file names an operating system in a `cfg` outside a
// per-system module (docs/rules/code.md, « Code rules »: OS-specific code sits behind
// a trait, in a `#[cfg(windows)]` / `#[cfg(target_os = "linux")]` /
// `#[cfg(target_os = "macos")]` submodule per system, and business code
// never names a system; ADR-0014, « Convention for OS-specific code »).
//
// The compiler and clippy cannot check this. Clippy's `disallowed_macros`
// sees macro calls (`cfg!`) only, never the `#[cfg(...)]` attributes this
// check reads, and its lists apply to the whole crate with no module
// selector (Clippy's lint list; the same research is in
// check-crate-responsibilities.mjs). cargo-modules reads the module graph,
// not attributes. So the rule is checked here, on the source, as
// check-file-length.mjs and check-crate-responsibilities.mjs are.
//
// What is a system `cfg`:
// - a `cfg` or `cfg_attr` attribute, or a `cfg!` macro, whose predicate
//   names `windows`, `unix`, `target_os` or `target_family`;
// - `target_arch` is not one: it selects a CPU (the voice's int8 kernels,
//   the bench's machine reading), not an operating system. It is out of this
//   ticket's scope (JAR-290) and listed for a later decision.
//
// Hard-coded system names and paths (`std::env::consts::OS`, `C:\`, `%APPDATA%`,
// a separator, a system folder read from an environment variable) were
// audited by JAR-290 on Linear, each with its refactor ticket; the ticket
// made the `cfg` the rule checked here automatically.
//
// What is allowed, without an entry:
// - a per-system implementation file: its name is `windows.rs`, `linux.rs`,
//   `macos.rs` or `unix.rs`, or it sits in a folder of that name
//   (ADR-0014's layout, e.g. `priority/linux.rs`);
// - the seam that selects such a module: a `mod name;` declaration or a `use`
//   re-export gated by a system `cfg`, which is exactly the pattern
//   ADR-0014 asks for. An inline `mod name { … }` is code, not a seam: it
//   goes to a file per system;
// - test code: a file under `tests/`, a file named `tests.rs` or
//   `*_tests.rs`, or anything inside a `#[cfg(test)]` module. Tests may
//   check a system's own behaviour; the rule is about business code.
//
// An exception is a file that is neither, with its reason: `ALLOWED` for a
// module that is the per-system switch itself, `PENDING` for a gap that a
// refactor ticket still owns (JAR-290's audit on Linear). The lists live in
// `check-os-less/exceptions.mjs`, a leaf both this script and its test read.
// Both fail on an entry that no longer matches a system cfg, as `#[expect]`
// reports a lint that no longer fires (ADR-0041): a fixed gap must remove
// its entry.
//
// A file the check cannot read is never silently passed: `main` reads every
// tracked file and lets a read error fail the run, as check-file-length.mjs
// does.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { ALLOWED, PENDING } from "./check-os-less/exceptions.mjs";

export { ALLOWED, PENDING };

/** The words of a `cfg` predicate that make it an operating system's. */
export const SYSTEM_KEYS = ["windows", "unix", "target_os", "target_family"];

/** A file named after a system, or under a folder of that name. */
export const SYSTEM_NAMES = ["windows", "linux", "macos", "unix"];

/** The most a `cfg` predicate may nest before something is wrong. */
const MAX_NESTING = 64;

/** Whether `path` is a per-system implementation file (ADR-0014's layout). */
export function perSystemFile(path) {
  const parts = path.split("/");
  const file = parts.at(-1) ?? "";
  if (SYSTEM_NAMES.includes(file.replace(/\.rs$/, ""))) return true;
  return parts.slice(0, -1).some((folder) => SYSTEM_NAMES.includes(folder));
}

/** Whether `path` is test code, where a system's own behaviour may be checked. */
export function testFile(path) {
  const parts = path.split("/");
  if (parts.includes("tests")) return true;
  const file = parts.at(-1) ?? "";
  return /(^|_)tests?\.rs$/.test(file);
}

/**
 * `source` with every comment and string literal replaced by spaces, its line
 * breaks kept, so an index in the result is an index in the source. A `cfg`
 * written in a doc comment or a demo string is then not code.
 */
export function maskNonCode(source) {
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
      blank(start, stop);
      index = stop;
      continue;
    }
    if (char === '"' || ((char === "b" || char === "c") && next === '"')) {
      const start = index;
      let end = char === '"' ? index + 1 : index + 2;
      while (end < length) {
        if (source[end] === "\\") {
          end += 2;
          continue;
        }
        if (source[end] === '"') {
          end++;
          break;
        }
        end++;
      }
      blank(start, end);
      index = end;
      continue;
    }
    if (char === "'") {
      // A char literal, not a lifetime: '\'', 'x', '\n' or '\u{…}'.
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

/** The 1-based line of `index` in `text`. */
function lineOf(text, index) {
  let line = 1;
  for (let cursor = 0; cursor < index && cursor < text.length; cursor++) {
    if (text[cursor] === "\n") line++;
  }
  return line;
}

/**
 * The `mod`/`use` declaration the attribute ending at `attributeClose`
 * applies to, as `{ keyword, index }`, or null. The attributes of one group
 * are skipped (`#[path]`, `#[expect]`), so the seam is found through them.
 */
function itemAfterAttribute(masked, attributeClose) {
  let index = attributeClose + 1;
  while (index < masked.length && /\s/.test(masked[index])) index++;
  if (masked[index] !== "]") return null;
  index++;
  for (;;) {
    while (index < masked.length && /\s/.test(masked[index])) index++;
    if (masked[index] !== "#") break;
    let bracket = index + 1;
    while (bracket < masked.length && /\s/.test(masked[bracket])) bracket++;
    if (masked[bracket] !== "[") break;
    const end = matching(masked, bracket, "[", "]");
    if (end === -1) return null;
    index = end + 1;
  }
  const item =
    /^(?:pub(?:\s*\([^)]*\))?\s+)?(?:async\s+|unsafe\s+|const\s+|default\s+)*(mod|use)\b/.exec(
      masked.slice(index, index + 200),
    );
  if (item === null) return null;
  // `mod name { … }` holds code: only `mod name;` selects a file.
  const inline =
    item[1] === "mod" && /^(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+[A-Za-z0-9_]+\s*\{/.test(masked.slice(index, index + 200));
  return { keyword: item[1], index, inline };
}

/**
 * The block of a test module gated by a `cfg` that names `test`, as the range
 * of the whole item, or null. `mod tests;` has no block: its file is
 * `tests.rs` and `testFile` skips it.
 */
function testModuleRange(masked, item) {
  const rest = /^mod\s+([A-Za-z0-9_]+)\s*/.exec(masked.slice(item.index));
  if (rest === null) return null;
  let index = item.index + rest[0].length;
  if (masked[index] === ";") return null;
  if (masked[index] !== "{") return null;
  const end = matching(masked, index, "{", "}");
  return end === -1 ? null : [item.index, end];
}

/**
 * Every system `cfg` of `source`, in order: its line, its predicate as
 * written, whether it is an attribute, whether it is the seam of a
 * `mod`/`use`, and whether it is test code.
 */
export function findSystemCfgs(source) {
  const masked = maskNonCode(source);
  const all = [];
  const regex = /\b(cfg|cfg_attr)\s*(!)?\s*\(/g;
  let match;
  while ((match = regex.exec(masked)) !== null) {
    const start = match.index;
    const isMacro = match[2] === "!";
    const open = masked.indexOf("(", start);
    const close = matching(masked, open, "(", ")");
    if (close === -1) continue;
    const predicate = masked.slice(open + 1, close);
    let attribute = false;
    let inner = false;
    let attributeStart = null;
    if (!isMacro) {
      let bracket = start - 1;
      while (bracket >= 0 && /\s/.test(masked[bracket])) bracket--;
      if (masked[bracket] === "[") {
        let hash = bracket - 1;
        while (hash >= 0 && /\s/.test(masked[hash])) hash--;
        if (masked[hash] === "#") {
          attribute = true;
          attributeStart = hash;
          inner = masked[hash + 1] === "!";
        }
      }
    }
    const item = attribute && !inner ? itemAfterAttribute(masked, close) : null;
    const seam =
      item !== null && !item.inline && (item.keyword === "mod" || item.keyword === "use");
    all.push({
      line: lineOf(masked, start),
      expression: source.slice(open + 1, close).trim(),
      predicate,
      attribute,
      seam,
      testGate: /\btest\b/.test(predicate),
      item,
      start: attributeStart ?? start,
    });
  }

  // A `#[cfg(test)]` module is test code even though its own predicate names
  // no system, so the ranges come from every cfg attribute, not only the
  // system ones.
  const testRanges = [];
  for (const cfg of all) {
    if (cfg.testGate && cfg.item !== null && cfg.item.keyword === "mod") {
      const range = testModuleRange(masked, cfg.item);
      // From the attribute, so a gate that names a system and `test` is inside.
      if (range !== null) testRanges.push([cfg.start, range[1]]);
    }
  }
  const isTest = (cfg) =>
    testRanges.some(([start, end]) => cfg.start >= start && cfg.start <= end);
  return all
    .filter((cfg) => SYSTEM_KEYS.some((key) => new RegExp(`\\b${key}\\b`).test(cfg.predicate)))
    .map((cfg) => ({
      line: cfg.line,
      expression: cfg.expression,
      attribute: cfg.attribute,
      seam: cfg.seam,
      test: isTest(cfg),
    }));
}

/**
 * What `scanFile` makes of `source`: the system cfgs it finds and the ones
 * that are violations, with the file's own exemption (test file, per-system
 * file) applied.
 */
export function scanFile(path, source) {
  const cfgs = findSystemCfgs(source);
  const exempt = testFile(path) || perSystemFile(path);
  const violations = [];
  let seams = 0;
  let perSystemOrTest = 0;
  for (const cfg of cfgs) {
    if (exempt || cfg.test) {
      perSystemOrTest++;
      continue;
    }
    if (cfg.seam) {
      seams++;
      continue;
    }
    violations.push({ path, line: cfg.line, expression: cfg.expression });
  }
  return { path, cfgs, violations, seams, perSystemOrTest };
}

/**
 * What is wrong with `files` (`[{ path, source }]`) given the exceptions:
 * each violation that no entry excuses, and each entry that no longer
 * matches one (ADR-0041).
 */
export function problems(files, allowed = ALLOWED, pending = PENDING) {
  const found = [];
  const violations = files.flatMap(({ path, source }) => scanFile(path, source).violations);
  const excused = new Set([...allowed, ...pending].map((entry) => entry.path));
  for (const violation of violations) {
    if (excused.has(violation.path)) continue;
    found.push(
      `${violation.path}:${violation.line}: system cfg \`${violation.expression}\` outside a per-system module: put it behind a trait in a module per system (docs/rules/code.md, « Code rules »; ADR-0014), or add the file to ALLOWED or PENDING with its reason`,
    );
  }
  const lists = [
    [allowed, "ALLOWED"],
    [pending, "PENDING"],
  ];
  for (const [list, name] of lists) {
    for (const entry of list) {
      const file = files.find((candidate) => candidate.path === entry.path);
      if (file === undefined) {
        found.push(`${entry.path}: listed in ${name} but the file is gone: remove the entry`);
      } else if (!violations.some((violation) => violation.path === entry.path)) {
        found.push(
          `${entry.path}: listed in ${name} but no system cfg outside a per-system module: remove the entry`,
        );
      }
    }
  }
  return found;
}

function trackedRustFiles() {
  return execFileSync("git", ["ls-files", "-z", "--", "*.rs"], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0 && !path.startsWith("vendor/"));
}

function main() {
  const files = trackedRustFiles().map((path) => ({ path, source: readFileSync(path, "utf8") }));
  const found = problems(files);
  if (found.length > 0) {
    for (const problem of found) console.error(problem);
    process.exit(1);
  }
  const scans = files.map(({ path, source }) => scanFile(path, source));
  const total = scans.reduce((sum, scan) => sum + scan.cfgs.length, 0);
  const seams = scans.reduce((sum, scan) => sum + scan.seams, 0);
  const exempt = scans.reduce((sum, scan) => sum + scan.perSystemOrTest, 0);
  const outside = scans.reduce((sum, scan) => sum + scan.violations.length, 0);
  console.log(
    `${files.length} Rust files, ${total} system cfgs: ${seams} module seams, ${exempt} in per-system files or tests, ${outside} outside (${ALLOWED.length} allowed, ${PENDING.length} pending)`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
