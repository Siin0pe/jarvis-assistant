import assert from "node:assert/strict";
import test from "node:test";
import { setImmediate as tick } from "node:timers/promises";

import { inPool, readGraphs } from "./module-graph.mjs";

/** Calls that end when the test ends them, and the order they started in. */
function held() {
  const running = new Map();
  const started = [];
  const call = (item) =>
    new Promise((resolve, reject) => {
      started.push(item);
      running.set(item, { resolve, reject });
    });
  const end = async (item, error) => {
    const { resolve, reject } = running.get(item);
    running.delete(item);
    if (error) reject(error);
    else resolve(`graph ${item}`);
    await tick();
  };
  return { call, end, running, started };
}

test("the first call runs alone, then never more than the limit", async () => {
  const { call, end, running, started } = held();
  const done = inPool([0, 1, 2, 3, 4, 5], call, 4);
  await tick();
  assert.deepEqual(started, [0]);
  await end(0);
  assert.deepEqual(started, [0, 1, 2, 3, 4]);
  assert.equal(running.size, 4);
  await end(3);
  assert.deepEqual(started, [0, 1, 2, 3, 4, 5]);
  assert.equal(running.size, 4);
  for (const item of [5, 4, 2, 1]) await end(item);
  assert.deepEqual(await done, [0, 1, 2, 3, 4, 5].map((item) => `graph ${item}`));
});

test("a failed call fails the whole, with the first failure in order", async () => {
  const { call, end, started } = held();
  const done = inPool([0, 1, 2, 3], call, 2);
  const refused = assert.rejects(done, /second/);
  await tick();
  await end(0);
  await end(2, new Error("third"));
  await end(1, new Error("second"));
  // Before the wait: a call started after the failure is never ended here, and
  // awaiting the pool would hang instead of failing.
  assert.deepEqual(started, [0, 1, 2]);
  await refused;
});

test("a first call that fails starts no other", async () => {
  const started = [];
  const call = async (item) => {
    started.push(item);
    throw new Error("first");
  };
  await assert.rejects(inPool([0, 1, 2], call, 2), /first/);
  assert.deepEqual(started, [0]);
});

test("graphs and error outputs come in the order of the targets", async () => {
  const errors = [];
  const targets = [{ name: "a" }, { name: "b" }, { name: "c" }];
  const graphOf = async ({ name }) => {
    if (name === "b") await tick();
    return { stdout: `graph ${name}`, stderr: `warning ${name}\n` };
  };
  const graphs = await readGraphs(targets, graphOf, { error: (line) => errors.push(line) });
  assert.deepEqual(graphs, ["graph a", "graph b", "graph c"]);
  assert.deepEqual(errors, ["warning a", "warning b", "warning c"]);
});

test("a killed call names its target and its signal", async () => {
  const graphOf = async () => {
    throw Object.assign(new Error("Command failed: cargo modules"), { signal: "SIGKILL" });
  };
  await assert.rejects(readGraphs([{ name: "a" }], graphOf), {
    message: "a: killed by SIGKILL: Command failed: cargo modules",
  });
});
