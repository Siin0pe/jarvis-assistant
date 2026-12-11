// Tests of check-crate-graph.mjs: what the graph between workspace crates is,
// what it refuses and when an entry is stale (ADR-0041).

import assert from "node:assert/strict";
import test from "node:test";

import { staleEntries, violations, workspaceEdges } from "./check-crate-graph.mjs";

/** A package as `cargo metadata` lists it, with `[name, kind]` dependencies. */
function pkg(name, dependencies = []) {
  return { name, dependencies: dependencies.map(([dep, kind = null]) => ({ name: dep, kind })) };
}

const core = pkg("core", [["protocol"], ["serde"]]);
const protocol = pkg("protocol", [["serde"]]);
const storage = pkg("storage", [["protocol"], ["core", "dev"]]);
const packages = [core, protocol, storage];

test("keeps only dependencies between workspace crates, with their kind", () => {
  assert.deepEqual(workspaceEdges(packages), [
    { from: "core", to: "protocol", dev: false },
    { from: "storage", to: "core", dev: true },
    { from: "storage", to: "protocol", dev: false },
  ]);
});

test("a crate that is both a normal and a development dependency counts as normal", () => {
  const both = pkg("a", [["b", "dev"], ["b"], ["b", "build"]]);
  assert.deepEqual(workspaceEdges([both, pkg("b")]), [{ from: "a", to: "b", dev: false }]);
});

test("an edge that no entry allows is refused, naming what the crate may use", () => {
  const edges = workspaceEdges(packages);
  const allowed = [{ from: "core", to: "protocol", reason: "r" }];
  const found = violations(edges, allowed, []);
  assert.equal(found.length, 2);
  assert.match(found[0], /storage has a development dependency on core/);
  assert.match(found[1], /storage has a dependency on protocol/);
  assert.deepEqual(violations(edges.slice(0, 1), allowed, []), []);
});

test("an adapter depending on the core is refused (the mutation of the rule)", () => {
  const adapter = pkg("storage", [["core"]]);
  const edges = workspaceEdges([core, protocol, adapter]);
  const allowed = [
    { from: "core", to: "protocol", reason: "r" },
    { from: "storage", to: "protocol", reason: "r" },
  ];
  const found = violations(edges, allowed, []);
  assert.ok(found.some((message) => /storage has a dependency on core/.test(message)));
});

test("a development edge may be allowed by a normal entry, not the reverse", () => {
  const edges = [
    { from: "a", to: "b", dev: true },
    { from: "c", to: "d", dev: false },
  ];
  assert.deepEqual(violations(edges.slice(0, 1), [{ from: "a", to: "b", reason: "r" }], []), []);
  assert.equal(violations(edges.slice(1), [], [{ from: "c", to: "d", reason: "r" }]).length, 1);
});

test("an entry whose dependency is gone is stale, and so is one naming an unknown crate", () => {
  const edges = workspaceEdges(packages);
  const allowed = [
    { from: "core", to: "protocol", reason: "r" },
    { from: "core", to: "storage", reason: "r" },
    { from: "core", to: "missing", reason: "r" },
  ];
  const found = staleEntries(edges, packages, allowed, []);
  assert.equal(found.length, 2);
  assert.match(found[0], /core no longer depends on storage/);
  assert.match(found[1], /no workspace crate is named missing/);
});

test("a normal entry is stale once the dependency is only a development one", () => {
  const edges = workspaceEdges(packages);
  const found = staleEntries(edges, packages, [{ from: "storage", to: "core", reason: "r" }], []);
  assert.equal(found.length, 1);
  assert.match(found[0], /storage no longer depends on core/);
});
