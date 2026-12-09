import assert from "node:assert/strict";
import test from "node:test";

import { check } from "./check-generated-bindings.mjs";
import { STEPS } from "./local-ci.mjs";

test("an unchanged bindings folder passes", () => {
  assert.equal(check(""), null);
  assert.equal(check("\n"), null);
});

test("a changed or untracked binding fails, with what changed", () => {
  const modified = " M crates/jarvis-shell/src/lib/protocol/Turn.ts\n";
  assert.match(check(modified), /Turn\.ts/);
  const untracked = "?? crates/jarvis-shell/src/lib/protocol/NewType.ts\n";
  assert.match(check(untracked), /NewType\.ts/);
});

test("the local CI runs the check, so a new untracked binding fails it", () => {
  const step = STEPS.find(({ name }) => name === "generated bindings unchanged");
  assert.ok(step, "the generated bindings step is in local-ci.mjs");
  assert.deepEqual(step.cmd, ["node", ".github/scripts/check-generated-bindings.mjs"]);
});
