import assert from "node:assert/strict";
import { test } from "node:test";

import {
  ALLOWED,
  declaredModules,
  extendsType,
  isTestFile,
  parentImports,
  parentOf,
  refusedImports,
} from "./check-parent-imports.mjs";

const parent = (source, testOnly = false) => ({ path: "a.rs", source, testOnly });

test("a child that takes its parent's function is refused", () => {
  const child = "use super::error_result;\n\nfn f() { error_result() }\n";
  assert.deepEqual(refusedImports("a/b.rs", child, parent("mod b;\nfn error_result() {}\n")), ["error_result"]);
});

test("a child that extends its parent's type may import it, and only it", () => {
  const child = "use super::{Database, Db};\n\nimpl Database {\n    fn f(&self) {}\n}\n";
  assert.deepEqual(refusedImports("a/b.rs", child, parent("mod b;\n")), ["Db"]);
});

test("a trait impl for the parent's type counts as extending it", () => {
  assert.ok(extendsType("impl<T> Store for Inner<T> {}\n", "Inner"));
  assert.ok(extendsType("impl ConnectionControl for Inner {\n}\n", "Inner"));
  assert.ok(!extendsType("fn f(inner: Inner) {}\n", "Inner"));
});

test("a sibling reached through the parent is no parent item", () => {
  const child = "use super::sql::{Db, from_sql};\nuse super::preview;\n";
  assert.deepEqual(refusedImports("a/b.rs", child, parent("mod b;\nmod sql;\nmod preview;\n")), []);
});

test("multi-line and nested imports are read by their first segment", () => {
  assert.deepEqual(parentImports("use super::{\n    sql::{a, b},\n    Inner,\n    self,\n};\n"), ["sql", "Inner"]);
  assert.deepEqual(parentImports("pub(crate) use super::Thing as Other;\n"), ["Thing"]);
});

test("test code may import its parent", () => {
  assert.ok(isTestFile("crates/x/src/a/tests.rs"));
  assert.ok(isTestFile("crates/x/src/a/tests/fakes.rs"));
  assert.ok(isTestFile("crates/x/src/onboarding_tests.rs"));
  assert.deepEqual(refusedImports("a/b.rs", "use super::f;\n", parent("#[cfg(test)]\nmod b;\n", true)), []);
  assert.deepEqual(refusedImports("a/b.rs", "mod tests {\n    use super::f;\n}\n", parent("mod b;\n")), []);
});

test("a test-only module is told from the others", () => {
  const modules = declaredModules("mod a;\n#[cfg(test)]\nmod tests;\npub(crate) mod b;\n");
  assert.deepEqual([...modules], [["a", false], ["tests", true], ["b", false]]);
});

test("the parent is the file that declares the child", () => {
  const files = { "src/a.rs": "mod b;\n", "src/lib.rs": "mod a;\n" };
  const read = (path) => files[path] ?? null;
  assert.equal(parentOf("src/a/b.rs", read).path, "src/a.rs");
  assert.equal(parentOf("src/a.rs", read).path, "src/lib.rs");
  assert.equal(parentOf("src/lib.rs", read), null);
  assert.equal(parentOf("src/z.rs", read), null);
});

test("every exception says why", () => {
  for (const entry of ALLOWED) {
    assert.ok(entry.reason?.length > 0, entry.file);
  }
});
