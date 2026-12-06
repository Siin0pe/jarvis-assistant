// Fails when the modules of a library crate import each other in a cycle,
// even through a third (AGENTS.md, « Split by dependency too »).
//
// cargo-modules builds the graph with rust-analyzer, so `use super::*`,
// re-exports and macros are resolved. Its own `--acyclic` flag is not used:
// it checks the graph before the filters, where a type and its method
// always form a cycle (the type owns the method, the method returns
// `Self`), so every crate fails (cargo-modules 0.28.0). This script keeps
// the modules and their « uses » edges, leaves out the crate root (it only
// declares and re-exports), and looks for cycles itself.

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const USES = /^\s*"([^"]+)"\s*->\s*"([^"]+)"\s*\[label="uses"/;

/**
 * Cycles accepted, each with its reason, as an `#[allow(…, reason)]` is.
 * A child that holds an `impl` block of its parent's type, split by domain,
 * names that type: AGENTS.md's one exception (Module layout).
 */
export const ALLOWED = [
  {
    modules: ["jarvis_core::permissions", "jarvis_core::permissions::card"],
    reason: "card.rs is `impl PermissionGate` split by domain: it imports the gate's type only",
  },
  {
    modules: ["jarvis_core::orchestrator", "jarvis_core::orchestrator::direct"],
    reason: "direct.rs is `impl Orchestrator` split by domain (the direct commands, JAR-114): it imports the orchestrator's type only",
  },
  {
    modules: ["jarvis_storage::database", "jarvis_storage::database::history"],
    reason: "history.rs is `impl Database` split by domain: it imports the type and its sibling sql",
  },
  {
    modules: ["jarvis_voice::stt", "jarvis_voice::stt::transducer"],
    reason: "temporary: transducer.rs imports the parent's SttError and Transcript; #76 moves them to stt/ports.rs, then remove this entry",
  },
];

/** Whether `cycle` is one of `allowed`. */
export function isAllowed(cycle, allowed = ALLOWED) {
  return allowed.some(
    ({ modules }) =>
      modules.length === cycle.length && [...modules].sort().every((module, i) => module === cycle[i]),
  );
}

/** The « uses » edges of a cargo-modules DOT graph, as [from, to] pairs. */
export function parseUses(dot) {
  const edges = [];
  for (const line of dot.split("\n")) {
    const match = USES.exec(line);
    if (match) {
      edges.push([match[1], match[2]]);
    }
  }
  return edges;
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
function isLibrary(kind) {
  return ["lib", "rlib", "dylib", "cdylib", "staticlib"].includes(kind);
}

/** The workspace's packages that have a library target. */
function libraryPackages() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], { encoding: "utf8" }),
  );
  return metadata.packages
    .map((pkg) => ({ pkg, lib: pkg.targets.find((target) => target.kind.some(isLibrary)) }))
    .filter(({ lib }) => lib !== undefined)
    .map(({ pkg, lib }) => ({ name: pkg.name, root: lib.name.replaceAll("-", "_") }));
}

function moduleGraph(packageName) {
  return execFileSync(
    "cargo",
    [
      "modules",
      "dependencies",
      "--lib",
      "-p",
      packageName,
      "--all-features",
      "--no-owns",
      "--no-fns",
      "--no-types",
      "--no-traits",
      "--no-externs",
      "--no-sysroot",
    ],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
  );
}

function main() {
  let failed = false;
  for (const { name, root } of libraryPackages()) {
    const cycles = findCycles(parseUses(moduleGraph(name)), root);
    const refused = cycles.filter((cycle) => !isAllowed(cycle));
    for (const cycle of cycles.filter((cycle) => isAllowed(cycle))) {
      console.log(`${name}: allowed: ${cycle.join(" <-> ")}`);
    }
    if (refused.length === 0) {
      console.log(`${name}: no module cycle`);
      continue;
    }
    failed = true;
    for (const cycle of refused) {
      console.error(`${name}: modules that import each other: ${cycle.join(" <-> ")}`);
    }
  }
  if (failed) {
    console.error(
      "Put the vocabulary they share in a leaf module both import (AGENTS.md, « Split by dependency too »).",
    );
    process.exit(1);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
