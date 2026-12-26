import assert from "node:assert/strict";
import test from "node:test";

import {
  checkResponsibilities,
  modulesGap,
  parseExternalUses,
  staleEntries,
  violations,
} from "./check-crate-responsibilities.mjs";

// The DOT cargo-modules 0.28.0 writes with `--no-owns --no-sysroot`: external
// items are nodes labelled `external <kind>|<path>`, and a module or one of
// its items has a `uses` edge to each of them.
const DOT = `
digraph {
    "app" [label="crate|app", fillcolor="#5397c8"]; // "crate" node
    "app::api" [label="pub mod|app::api", fillcolor="#81c169"]; // "mod" node
    "app::db" [label="pub mod|app::db", fillcolor="#81c169"]; // "mod" node
    "app::db::queries" [label="pub(self) mod|app::db::queries", fillcolor="#db5367"]; // "mod" node
    "app::db::queries::load" [label="pub(self) fn|app::db::queries::load", fillcolor="#db5367"]; // "fn" node
    "app::db::Database" [label="pub struct|app::db::Database", fillcolor="#81c169"]; // "struct" node
    "rusqlite::Connection" [label="external struct|rusqlite::Connection", fillcolor="#81c169"]; // "struct" node
    "reqwest::Client" [label="external struct|reqwest::Client", fillcolor="#81c169"]; // "struct" node
    "jarvis_protocol::Turn" [label="external struct|jarvis_protocol::Turn", fillcolor="#81c169"]; // "struct" node
    "app::api" -> "app::db::queries" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "app::db::queries" -> "rusqlite::Connection" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "app::db::queries::load" -> "rusqlite::Connection" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "app::db::Database" -> "reqwest::Client" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "app::api" -> "jarvis_protocol::Turn" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
}
`;

const RESPONSIBILITIES = [
  { pkg: "app", crate: "rusqlite", module: "app::db", reason: "the database's own adapter" },
];

test("reads an external crate use from the module that holds it, not the item", () => {
  assert.deepEqual(parseExternalUses(DOT, "app", ["jarvis_protocol"]), [
    { pkg: "app", module: "app::db", crate: "reqwest" },
    { pkg: "app", module: "app::db::queries", crate: "rusqlite" },
  ]);
});

test("a workspace crate is not an outside crate", () => {
  const uses = parseExternalUses(DOT, "app", ["jarvis_protocol"]);
  assert.equal(uses.some(({ crate }) => crate === "jarvis_protocol"), false);
});

test("an allowed module and the modules under it may use the crate", () => {
  const uses = [
    { pkg: "app", module: "app::db", crate: "rusqlite" },
    { pkg: "app", module: "app::db::queries", crate: "rusqlite" },
  ];
  assert.deepEqual(violations(uses, RESPONSIBILITIES), []);
});

test("a module outside the responsibility is a violation", () => {
  const uses = [{ pkg: "app", module: "app::api", crate: "rusqlite" }];
  const found = violations(uses, RESPONSIBILITIES);
  assert.equal(found.length, 1);
  assert.match(found[0], /app::api uses rusqlite/);
  assert.match(found[0], /app::db/);
});

test("a crate no entry allows in this package is a violation", () => {
  const responsibilities = [{ pkg: "other", crate: "rusqlite", module: "other::db", reason: "its database" }];
  const uses = [{ pkg: "app", module: "app::db", crate: "rusqlite" }];
  const found = violations(uses, responsibilities);
  assert.equal(found.length, 1);
  assert.match(found[0], /uses rusqlite.*no module of this crate may use:/s);
});

test("a crate no entry maps is free", () => {
  const uses = [{ pkg: "app", module: "app::api", crate: "serde" }];
  assert.deepEqual(violations(uses, RESPONSIBILITIES), []);
});

test("an exact entry covers its own module only", () => {
  const entry = { pkg: "app", crate: "rusqlite", module: "app", exact: true, reason: "the root wires it" };
  assert.deepEqual(violations([{ pkg: "app", module: "app", crate: "rusqlite" }], [entry]), []);
  const found = violations([{ pkg: "app", module: "app::api", crate: "rusqlite" }], [entry]);
  assert.equal(found.length, 1);
  assert.match(found[0], /belongs to app/);
});

test("a crate one package owns is refused in another package", () => {
  const uses = [{ pkg: "other", module: "other::api", crate: "rusqlite" }];
  const found = violations(uses, RESPONSIBILITIES);
  assert.equal(found.length, 1);
  assert.match(found[0], /no module of this crate may use/);
});

test("a responsibility whose module exists but no longer uses the crate is reported", () => {
  const modules = new Map([["app", new Set(["app", "app::api", "app::db"])]]);
  const found = staleEntries([], modules, RESPONSIBILITIES);
  assert.equal(found.length, 1);
  assert.match(found[0], /app::db.*rusqlite/);
  assert.match(found[0], /remove the entry/);
});

test("a responsibility whose systems do not include this one is not reported", () => {
  const modules = new Map([["app", new Set(["app", "app::api"])]]);
  const entry = { ...RESPONSIBILITIES[0], platforms: ["macos"] };
  assert.deepEqual(staleEntries([], modules, [entry], "linux"), []);
});

test("a responsibility that names a module the package does not declare is reported", () => {
  const modules = new Map([["app", new Set(["app", "app::api"])]]);
  const found = staleEntries([], modules, RESPONSIBILITIES, "linux");
  assert.equal(found.length, 1);
  assert.match(found[0], /no module app::db.*fix or remove the entry/);
});

test("a graph with no module is refused, never read as nothing to check", () => {
  assert.match(modulesGap("digraph {}"), /no module/);
  assert.equal(modulesGap(DOT), null);
});

test("an entry that names no workspace package is reported", () => {
  const modules = new Map([["app", new Set(["app"])]]);
  const found = staleEntries(
    [],
    modules,
    [{ pkg: "missing", crate: "rusqlite", module: "missing::db", reason: "typo" }],
  );
  assert.equal(found.length, 1);
  assert.match(found[0], /missing.*no workspace package/);
});

/**
 * The verdict of the check on one target whose call is `graphOf`, and its
 * errors. No responsibility is listed, so no stale entry can fail it.
 */
async function verdict(graphOf) {
  const errors = [];
  const report = { log: () => {}, error: (line) => errors.push(line) };
  const targets = [{ name: "app (lib)", pkg: "app", root: "app" }];
  const failed = await checkResponsibilities(targets, graphOf, report, []);
  return { failed, errors: errors.join("\n") };
}

test("a whole graph passes the check", async () => {
  const { failed, errors } = await verdict(async () => ({ stdout: DOT, stderr: "" }));
  assert.equal(errors, "");
  assert.equal(failed, false);
});

test("an empty graph fails the check", async () => {
  for (const stdout of ["", "digraph {\n}\n"]) {
    const { failed, errors } = await verdict(async () => ({ stdout, stderr: "" }));
    assert.equal(failed, true);
    assert.match(errors, /app \(lib\): cargo modules returned no/);
  }
});

test("a truncated graph fails the check", async () => {
  const stdout = DOT.slice(0, DOT.lastIndexOf("}"));
  const { failed, errors } = await verdict(async () => ({ stdout, stderr: "" }));
  assert.equal(failed, true);
  assert.match(errors, /app \(lib\): the DOT digraph is truncated/);
});

test("a cargo modules that fails fails the check", async () => {
  const { failed, errors } = await verdict(async () => {
    throw new Error("Command failed: cargo modules");
  });
  assert.equal(failed, true);
  assert.match(errors, /app \(lib\): Command failed/);
});
