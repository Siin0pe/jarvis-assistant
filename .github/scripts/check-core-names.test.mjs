// Tests of check-core-names.mjs: which provider or plugin names the core,
// the protocol and the HUD may not hold, what is not read, and when an
// exception is stale.

import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  excluded,
  occurrencesIn,
  pluginIds,
  problems,
  stripTestCode,
} from "./check-core-names.mjs";

const NAMES = {
  providers: ["google", "googleapis", "outlook", "open-meteo"],
  pluginIds: ["jarvis.mail", "jarvis.mail_templates"],
};

/** The names and lines `occurrencesIn` finds in `source`. */
function namesIn(path, source) {
  return occurrencesIn(path, source, NAMES).map(({ line, name, kind }) => [line, name, kind]);
}

test("a provider name or a plugin identifier in a checked source is found with its line", () => {
  const source = [
    "const LINK: &str = \"https://googleapis.com\";",
    "pub const NAME: &str = \"Google Agenda\";",
    "const PLUGIN: &str = \"jarvis.mail\";",
    "fn outlook() {}",
  ].join("\n");
  assert.deepEqual(namesIn("crates/jarvis-core/src/a.rs", source), [
    [1, "googleapis", "provider"],
    [2, "google", "provider"],
    [3, "jarvis.mail", "plugin"],
    [4, "outlook", "provider"],
  ]);
});

test("a provider name is found in camel case and around a name, not inside another word", () => {
  const source = [
    "enum Id { GoogleCalendar, OutlookCalendar }",
    "const URL: &str = \"https://graph.microsoft.com/v1.0\";",
    "const WORD: &str = \"googled outlookish\";",
    "const SERVICE: &str = \"open-meteo.com\";",
  ].join("\n");
  assert.deepEqual(
    namesIn("crates/jarvis-protocol/src/a.rs", source).map(([, name]) => name),
    ["google", "outlook", "open-meteo"],
  );
});

test("a provider name is found inside a camel-case identifier and under its other spellings", () => {
  const source = "fn connectGmail() {} enum P { SignInGoogle } mod open_meteo; struct OpenMeteo; struct MSGoogle;";
  const names = { providers: ["gmail", "google", "open-meteo"], pluginIds: [] };
  assert.deepEqual(
    occurrencesIn("crates/jarvis-core/src/a.rs", source, names).map(({ name }) => name),
    ["gmail", "google", "google", "open-meteo", "open-meteo"],
  );
});

test("the HUD's text catalogues are read", () => {
  assert.deepEqual(namesIn("crates/jarvis-shell/src/lib/texts/a/texts/fr.ftl", "a = Google"), [
    [1, "google", "provider"],
  ]);
});

test("only what a test build alone compiles is left out", () => {
  for (const gate of ["not(test)", 'any(test, feature = "x")', "all(windows, not(test))"]) {
    const source = `#[cfg(${gate})]\nconst A: &str = "Google";`;
    assert.deepEqual(namesIn("crates/jarvis-core/src/a.rs", source), [[2, "google", "provider"]], gate);
  }
  assert.deepEqual(namesIn("crates/jarvis-core/src/a.rs", '#[cfg(all(windows, test))]\nconst A: &str = "Google";'), []);
});

test("a cfg(test) field or variant does not hide the code after it", () => {
  for (const holder of [
    "struct S { #[cfg(test)] probe: u8, }",
    "struct S { #[cfg(test)] union: u8, a: u8 }",
    "enum E { A, #[cfg(test)] Probe }",
    "fn f(a: u8, #[cfg(test)] probe: u8) {}",
    "struct T(u8, #[cfg(test)] u8);",
  ]) {
    const source = `${holder}\nfn production() { let _ = "Google"; }`;
    assert.deepEqual(namesIn("crates/jarvis-core/src/a.rs", source), [[2, "google", "provider"]], holder);
  }
});

test("a plugin identifier is not matched inside a longer identifier", () => {
  const source = "const A: &str = \"jarvis.mail_templates\"; const B: &str = \"jarvis.mail\";";
  assert.deepEqual(namesIn("crates/jarvis-protocol/src/a.rs", source), [
    [1, "jarvis.mail", "plugin"],
    [1, "jarvis.mail_templates", "plugin"],
  ]);
});

test("tests, fixtures, mocks, demos and generated bindings are not read", () => {
  const source = "const NAME: &str = \"Google\";";
  for (const path of [
    "crates/jarvis-core/tests/it/run.rs",
    "crates/jarvis-core/src/tests.rs",
    "crates/jarvis-core/src/a/test_support.rs",
    "crates/jarvis-protocol/src/mock/known.rs",
    "crates/jarvis-shell/src/lib/protocol/CatalogueEntry.ts",
    "crates/jarvis-shell/src/lib/demo/EdgesDemo.svelte",
    "crates/jarvis-shell/src/lib/texts/fixtures.ts",
    "crates/jarvis-shell/src/lib/ui/test/mount.ts",
    "crates/jarvis-shell/src/lib/stores/hud.test.ts",
  ]) {
    assert.equal(excluded(path), true, path);
    assert.deepEqual(occurrencesIn(path, source, NAMES), [], path);
  }
  assert.equal(excluded("crates/jarvis-core/src/weather.rs"), false);
});

test("a Rust item gated by cfg(test), including a macro body, is not read", () => {
  const source = [
    "pub const NAME: &str = \"Google\";",
    "#[cfg(test)]",
    "mod tests {",
    "    const TEST_NAME: &str = \"Outlook\";",
    "    fn nested() { let _ = \"Google\"; }",
    "}",
    "macro_rules! messages {",
    "    () => {",
    "        #[cfg(test)]",
    "        const DECLARED: &[(&str, &[(&str, &str)])] =",
    "            &[(\"gmail\", &[(\"a\", \"b\")])];",
    "    };",
    "}",
    "pub const LAST: &str = \"Open-Meteo\";",
  ].join("\n");
  const stripped = stripTestCode(source);
  assert.equal(stripped.split("\n").length, source.split("\n").length);
  assert.deepEqual(namesIn("crates/jarvis-core/src/a.rs", source), [
    [1, "google", "provider"],
    [14, "open-meteo", "provider"],
  ]);
});

test("plugin identifiers come from the manifests of plugins/", () => {
  const root = mkdtempSync(join(tmpdir(), "core-names-"));
  try {
    for (const [folder, id] of [
      ["zeta", "jarvis.zeta"],
      ["alpha", "jarvis.alpha_tools"],
    ]) {
      mkdirSync(join(root, folder));
      writeFileSync(
        join(root, folder, "jarvis-plugin.toml"),
        `# comment\n[plugin]\nname = { en = "A", fr = "A" }\nid = "${id}"\n`,
      );
    }
    assert.deepEqual(pluginIds(root), ["jarvis.alpha_tools", "jarvis.zeta"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("an exception excuses its exact count, and an occurrence past it fails with file and line", () => {
  const files = [
    {
      path: "crates/jarvis-core/src/a.rs",
      source: "// Google\nconst A: &str = \"Google\";\n",
    },
  ];
  const exceptions = [{ name: "google", reason: "r", files: { "crates/jarvis-core/src/a.rs": 2 } }];
  assert.deepEqual(problems(files, exceptions, NAMES), []);
  exceptions[0].files["crates/jarvis-core/src/a.rs"] = 1;
  const found = problems(files, exceptions, NAMES);
  assert.equal(found.length, 2);
  assert.match(found[0], /^crates\/jarvis-core\/src\/a\.rs:1: provider name `google`.*2 in this file, 1 allowed/);
  assert.match(found[1], /^crates\/jarvis-core\/src\/a\.rs:2: provider name `google`/);
});

test("a new occurrence in another file fails with its file and line", () => {
  const files = [
    { path: "crates/jarvis-core/src/a.rs", source: "// Google\n" },
    { path: "crates/jarvis-shell/src/lib/texts/connections.ts", source: "// Outlook\n" },
  ];
  const exceptions = [{ name: "google", reason: "r", files: { "crates/jarvis-core/src/a.rs": 1 } }];
  const found = problems(files, exceptions, NAMES);
  assert.equal(found.length, 1);
  assert.match(found[0], /connections\.ts:1: provider name `outlook`/);
});

test("an exception that no longer matches, is empty, or is larger than the count fails", () => {
  const files = [{ path: "crates/jarvis-protocol/src/a.rs", source: "// Google\n" }];
  const emptyGroup = problems([], [{ name: "google", reason: "r", files: {} }], NAMES);
  assert.equal(emptyGroup.length, 1);
  assert.match(emptyGroup[0], /google has no file entry: remove the entry/);
  const empty = problems([{ path: "crates/jarvis-protocol/src/a.rs", source: "" }], [
    { name: "google", reason: "r", files: { "crates/jarvis-protocol/src/a.rs": 1 } },
  ], NAMES);
  assert.equal(empty.length, 1);
  assert.match(empty[0], /no occurrence remains: remove the entry/);
  const absent = problems([], [
    { name: "google", reason: "r", files: { "crates/jarvis-core/src/gone.rs": 1 } },
  ], NAMES);
  assert.equal(absent.length, 1);
  assert.match(absent[0], /gone\.rs: listed in EXCEPTIONS.*no occurrence remains/);
  const lower = problems(files, [
    { name: "google", reason: "r", files: { "crates/jarvis-protocol/src/a.rs": 2 } },
  ], NAMES);
  assert.equal(lower.length, 1);
  assert.match(lower[0], /but 1 remain: lower the entry to 1/);
});

test("an exception naming no known provider or plugin fails", () => {
  const exceptions = [{ name: "unknown", reason: "r", files: { "crates/jarvis-core/src/a.rs": 1 } }];
  const found = problems([], exceptions, NAMES);
  assert.equal(found.length, 1);
  assert.match(found[0], /unknown is no provider name nor plugin identifier: remove the entry/);
});
