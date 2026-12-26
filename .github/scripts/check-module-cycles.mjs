// Fails when the modules of a crate's library or binary import each other in
// a cycle, even through a third (docs/rules/code.md, « Split by dependency too »), and
// when an accepted cycle of `ALLOWED` is no longer found: an exception that
// no longer applies is removed, as `#[expect]` reports a lint that no longer
// fires.
//
// cargo-modules builds the graph with rust-analyzer, so `use super::*`,
// re-exports and macros are resolved. Its own `--acyclic` flag is not used:
// it checks the graph before the filters, where a type and its method
// always form a cycle (the type owns the method, the method returns
// `Self`), so every crate fails (cargo-modules 0.28.0). This script keeps
// the modules and their « uses » edges, leaves out the crate root (it only
// declares and re-exports), and looks for cycles itself.

import { execFile, execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { measure } from "./measure.mjs";
import { promisify } from "node:util";

import { cargoMetadata } from "./cargo-metadata.mjs";
import {
  MODULES_VERSION,
  graphGap,
  moduleTargets,
  parseUses,
  readGraphs,
  versionGap,
} from "./module-graph.mjs";

const run = promisify(execFile);

export { MODULES_VERSION, graphGap, moduleTargets, parseUses, versionGap };

/**
 * Cycles accepted, each with its reason, as an `#[expect(…, reason)]` is:
 * `{ modules: ["app::a", "app::a::b"], reason: "…" }`. None today: a child
 * that holds an `impl` block of its parent's type, AGENTS.md's one
 * exception (Module layout), forms no cycle while the parent uses nothing
 * of the child; the types they share go in a leaf (`permissions/card.rs`).
 */
export const ALLOWED = [];

/** Whether `cycle`, sorted, is the cycle of `modules`. */
function sameCycle(modules, cycle) {
  return modules.length === cycle.length && [...modules].sort().every((module, i) => module === cycle[i]);
}

/** Whether `cycle` is one of `allowed`. */
export function isAllowed(cycle, allowed = ALLOWED) {
  return allowed.some(({ modules }) => sameCycle(modules, cycle));
}

/** The entries of `allowed` that match none of `cycles`, found in every crate. */
export function unusedAllowed(cycles, allowed = ALLOWED) {
  return allowed.filter(({ modules }) => !cycles.some((cycle) => sameCycle(modules, cycle)));
}

/**
 * The cycles between the modules of `edges`, leaving out the crate root
 * `root` and the edges of a module to itself. Each cycle is the sorted
 * list of its modules (Tarjan's strongly connected components).
 */
export function findCycles(edges, root) {
  const graph = new Map();
  for (const [from, to] of edges) {
    if (from === root || to === root || from === to) {
      continue;
    }
    if (!graph.has(from)) graph.set(from, new Set());
    if (!graph.has(to)) graph.set(to, new Set());
    graph.get(from).add(to);
  }

  const index = new Map();
  const low = new Map();
  const stack = [];
  const onStack = new Set();
  const cycles = [];
  let counter = 0;

  function strong(node) {
    index.set(node, counter);
    low.set(node, counter);
    counter += 1;
    stack.push(node);
    onStack.add(node);
    for (const next of graph.get(node)) {
      if (!index.has(next)) {
        strong(next);
        low.set(node, Math.min(low.get(node), low.get(next)));
      } else if (onStack.has(next)) {
        low.set(node, Math.min(low.get(node), index.get(next)));
      }
    }
    if (low.get(node) === index.get(node)) {
      const component = [];
      let member;
      do {
        member = stack.pop();
        onStack.delete(member);
        component.push(member);
      } while (member !== node);
      if (component.length > 1) {
        cycles.push(component.sort());
      }
    }
  }

  for (const node of [...graph.keys()].sort()) {
    if (!index.has(node)) {
      strong(node);
    }
  }
  return cycles;
}

/** A library target kind: `lib`, or the explicit kinds Tauri's crate lists. */

function workspaceTargets() {
  return moduleTargets(cargoMetadata({ noDeps: true }).packages);
}

function moduleGraph({ pkg, select }) {
  return run(
    "cargo",
    [
      "modules",
      "dependencies",
      ...select,
      "-p",
      pkg,
      "--all-features",
      "--no-owns",
      "--no-fns",
      "--no-types",
      "--no-traits",
      "--no-externs",
      "--no-sysroot",
    ],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
}

/**
 * Whether the check fails on `targets`, their graphs read from `graphOf`;
 * what it found is written to `report`.
 */
export async function checkCycles(targets, graphOf, report = console) {
  let failed = false;
  let graphs;
  try {
    graphs = await readGraphs(targets, graphOf, report);
  } catch (error) {
    report.error(error.message);
    return true;
  }
  const found = [];
  for (const [index, target] of targets.entries()) {
    const dot = graphs[index];
    const gap = graphGap(dot, target.root);
    if (gap !== null) {
      failed = true;
      report.error(`${target.name}: ${gap}`);
      continue;
    }
    const cycles = findCycles(parseUses(dot), target.root);
    found.push(...cycles);
    const refused = cycles.filter((cycle) => !isAllowed(cycle));
    for (const cycle of cycles.filter((cycle) => isAllowed(cycle))) {
      report.log(`${target.name}: allowed: ${cycle.join(" <-> ")}`);
    }
    if (refused.length === 0) {
      report.log(`${target.name}: no module cycle`);
      continue;
    }
    failed = true;
    for (const cycle of refused) {
      report.error(`${target.name}: modules that import each other: ${cycle.join(" <-> ")}`);
    }
  }
  if (failed) {
    report.error(
      "Put the vocabulary they share in a leaf module both import (docs/rules/code.md, « Split by dependency too »).",
    );
  }
  for (const { modules } of unusedAllowed(found)) {
    failed = true;
    report.error(`allowed cycle no longer found, remove it from ALLOWED: ${modules.join(" <-> ")}`);
  }
  return failed;
}

async function main() {
  const version = execFileSync("cargo", ["modules", "--version"], { encoding: "utf8" });
  const wrongVersion = versionGap(version);
  if (wrongVersion !== null) {
    console.error(wrongVersion);
    process.exit(1);
  }
  await measure(workspaceTargets(), moduleGraph);
  // Not process.exit: it can cut what is still being written to a pipe.
  if (await checkCycles(workspaceTargets(), moduleGraph)) {
    process.exitCode = 1;
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await main();
}
