// Fails when a child module imports an item of its parent beyond the type
// its own `impl` blocks extend (docs/rules/code.md, « Split by dependency
// too »).
//
// Such an import is a cycle: the parent declares and calls the child, the
// child takes the parent's function, constant or type. check-module-cycles.mjs
// cannot see it when the parent calls the child by its path (`child::run()`)
// instead of importing it, since cargo-modules then draws no « uses » edge
// from the parent. So the rule is checked here, on the source, as
// check-os-less.mjs is.
//
// What is allowed, without an entry:
// - a child that holds `impl` blocks of its parent's type, split by domain
//   (`database/history.rs` with `impl Database`), the rule's one exception:
//   it may import that type, and only it;
// - an import of a sibling module through the parent (`use super::sql::Db`);
// - test code: a file under a `tests/` folder, a file named `tests.rs` or
//   `*_tests.rs`, a module its parent declares under `#[cfg(test)]`, and
//   any indented `use` (inside an inline module, such as `mod tests`).
//
// An exception is a child, with its reason, in `ALLOWED`; an entry that no
// longer matches fails the check, as `#[expect]` reports a lint that no
// longer fires (ADR-0041). A file the check cannot read fails the run.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** Accepted children, each `{ file, items: [...], reason }`. None today. */
export const ALLOWED = [];

/** The modules `source` declares (`mod name;`), and which are test-only. */
export function declaredModules(source) {
  const modules = new Map();
  const lines = source.split("\n");
  lines.forEach((line, i) => {
    const found = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([a-z_0-9]+)\s*;/.exec(line);
    if (found) {
      // Only the attributes right above it: `#[cfg(test)]` on `mod tests;`
      // says nothing of the next declaration.
      let testOnly = false;
      for (let j = i - 1; j >= 0 && /^\s*#\[/.test(lines[j]); j -= 1) {
        testOnly ||= /#\[cfg\(test\)\]/.test(lines[j]);
      }
      modules.set(found[1], testOnly);
    }
  });
  return modules;
}

/** The first segment of each name a top-level `use super::…;` imports. */
export function parentImports(source) {
  const names = [];
  for (const match of source.matchAll(/^(?:pub(?:\([^)]*\))?\s+)?use\s+super::([\s\S]*?);/gm)) {
    let path = match[1].trim();
    if (path.startsWith("{")) {
      path = path.slice(1, path.lastIndexOf("}"));
    }
    let depth = 0;
    let current = "";
    for (const char of path) {
      if (char === "{") depth += 1;
      if (char === "}") depth -= 1;
      if (char === "," && depth === 0) {
        names.push(current);
        current = "";
      } else {
        current += char;
      }
    }
    names.push(current);
  }
  return names
    .map((name) => name.trim().split("::")[0].split(/\s/)[0])
    .filter((name) => name !== "" && name !== "self" && name !== "super" && name !== "*");
}

/** Whether `source` holds an `impl` block of `item` (`impl X`, `impl T for X`). */
export function extendsType(source, item) {
  const escaped = item.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`^\\s*impl(?:<[^>]*>)?\\s+(?:[\\w:<>, ]+\\s+for\\s+)?${escaped}\\b`, "m").test(source);
}

/** Whether `file` is test code by its path. */
export function isTestFile(file) {
  const name = basename(file);
  return /(^|\/)tests\//.test(file) || name === "tests.rs" || name.endsWith("_tests.rs");
}

/**
 * The parent of `file` among `read(path)`'s files: the one that declares
 * `mod <name>;`. `null` for a crate root or a file no candidate declares.
 */
export function parentOf(file, read) {
  const name = basename(file, ".rs");
  if (["lib", "main", "mod"].includes(name)) {
    return null;
  }
  const dir = dirname(file);
  const candidates = [`${dir}.rs`, join(dir, "mod.rs").replaceAll("\\", "/"), `${dir}/lib.rs`, `${dir}/main.rs`];
  for (const candidate of candidates) {
    const source = read(candidate);
    if (source !== null && declaredModules(source).has(name)) {
      return { path: candidate, source, testOnly: declaredModules(source).get(name) };
    }
  }
  return null;
}

/** The items of its parent `file` imports beyond its own `impl` blocks. */
export function refusedImports(file, source, parent) {
  if (isTestFile(file) || parent.testOnly) {
    return [];
  }
  const modules = declaredModules(parent.source);
  return parentImports(source).filter((item) => !modules.has(item) && !extendsType(source, item));
}

function trackedRustFiles() {
  return execFileSync("git", ["ls-files", "crates/*.rs", "plugins/*.rs"], { encoding: "utf8" })
    .split("\n")
    .filter((file) => file !== "");
}

function main() {
  const read = (path) => (existsSync(path) ? readFileSync(path, "utf8") : null);
  const found = [];
  let failed = false;
  for (const file of trackedRustFiles()) {
    const parent = parentOf(file, read);
    if (parent === null) {
      continue;
    }
    const items = refusedImports(file, readFileSync(file, "utf8"), parent);
    if (items.length === 0) {
      continue;
    }
    const allowed = ALLOWED.find((entry) => entry.file === file);
    if (allowed !== undefined) {
      found.push(file);
      continue;
    }
    failed = true;
    console.error(`${file} imports its parent's ${items.join(", ")} (${parent.path})`);
  }
  if (failed) {
    console.error(
      "Put the vocabulary they share in a leaf module both import (docs/rules/code.md, « Split by dependency too »).",
    );
  }
  for (const { file } of ALLOWED.filter((entry) => !found.includes(entry.file))) {
    failed = true;
    console.error(`allowed child no longer imports its parent, remove it from ALLOWED: ${file}`);
  }
  if (failed) {
    process.exit(1);
  }
  console.log("no child imports its parent's items beyond its own impl blocks");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
