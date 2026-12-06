import assert from "node:assert/strict";
import test from "node:test";

import { findCycles, isAllowed, parseUses } from "./check-module-cycles.mjs";

const DOT = `
digraph {
    "app" -> "app::a" [label="owns", color="#000000"] [constraint=true]; // "owns" edge
    "app::a" -> "app::b" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "app::b" -> "app::a" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
}
`;

test("reads the uses edges only", () => {
  assert.deepEqual(parseUses(DOT), [
    ["app::a", "app::b"],
    ["app::b", "app::a"],
  ]);
});

test("finds two modules that import each other", () => {
  assert.deepEqual(findCycles(parseUses(DOT), "app"), [["app::a", "app::b"]]);
});

test("finds a cycle through a third module", () => {
  const edges = [
    ["app::a", "app::b"],
    ["app::b", "app::c"],
    ["app::c", "app::a"],
    ["app::c", "app::leaf"],
  ];
  assert.deepEqual(findCycles(edges, "app"), [["app::a", "app::b", "app::c"]]);
});

test("layers from the leaves to the root are no cycle", () => {
  const edges = [
    ["app::service", "app::rules"],
    ["app::service", "app::ports"],
    ["app::rules", "app::ports"],
  ];
  assert.deepEqual(findCycles(edges, "app"), []);
});

test("leaves out the crate root and a module's edge to itself", () => {
  // The root declares and re-exports every module: it would close a cycle
  // with any module that names a re-exported path.
  const edges = [
    ["app", "app::a"],
    ["app::a", "app"],
    ["app::a", "app::a"],
  ];
  assert.deepEqual(findCycles(edges, "app"), []);
});

test("an allowed cycle matches whatever the order of its modules", () => {
  const allowed = [{ modules: ["app::db::history", "app::db"], reason: "impl Database split by domain" }];
  assert.equal(isAllowed(["app::db", "app::db::history"], allowed), true);
  assert.equal(isAllowed(["app::db", "app::db::other"], allowed), false);
  assert.equal(isAllowed(["app::db", "app::db::history", "app::x"], allowed), false);
});
