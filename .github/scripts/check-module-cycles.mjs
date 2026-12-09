// Fails when the modules of a crate's library or binary import each other in
// a cycle, even through a third (AGENTS.md, « Split by dependency too »), and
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

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const USES = /^\s*"([^"]+)"\s*->\s*"([^"]+)"\s*\[label="uses"/;
const NODE = /^\s*"([^"]+)"\s*\[/;
const DIGRAPH = /^\s*digraph\s*\{/m;

/** The cargo-modules release CI installs, whose DOT this script reads. */
export const MODULES_VERSION = "0.28.0";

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

/** The modules a cargo-modules DOT graph declares, its crate root included. */
export function moduleNodes(dot) {
  const modules = [];
  for (const line of dot.split("\n")) {
    const match = NODE.exec(line);
    if (match) {
      modules.push(match[1]);
    }
  }
  return modules;
}

/**
 * What is wrong with `output`, the `cargo modules --version` line: `null`
 * when it is the pinned release, else a message. Another release may write
 * DOT this script cannot read, which would pass every target silently.
 */
export function versionGap(output) {
  if (output.includes(MODULES_VERSION)) return null;
  return `cargo-modules ${MODULES_VERSION} is required (install: cargo install cargo-modules@${MODULES_VERSION} --locked), found ${output.trim() || "no version"}`;
}

/**
 * What is wrong with a target's `dot` graph: `null` when it was read, else a
 * message. A graph without a `digraph`, or with several modules and no
 * « uses » edge at all, is not « no cycle »: it is a graph this script could
 * not read, and the check fails closed.
 */
export function graphGap(dot, root) {
  if (!DIGRAPH.test(dot)) {
    return "cargo modules returned no DOT digraph: check its version and options";
  }
  const modules = moduleNodes(dot).filter((module) => module !== root);
  if (modules.length > 1 && parseUses(dot).length === 0) {
    return `${modules.length} modules but no "uses" edge at all: the DOT format changed (expected cargo-modules ${MODULES_VERSION})`;
  }
  return null;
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

/**
 * The library and binary targets of the workspace's packages, each with the
 * cargo-modules option that selects it and its root module's name.
 */
export function moduleTargets(packages) {
  return packages.flatMap((pkg) =>
    pkg.targets.flatMap((target) => {
      const root = target.name.replaceAll("-", "_");
      if (target.kind.some(isLibrary)) {
        return [{ name: `${pkg.name} (lib)`, pkg: pkg.name, select: ["--lib"], root }];
      }
      if (target.kind.includes("bin")) {
        return [{ name: `${pkg.name} (bin ${target.name})`, pkg: pkg.name, select: ["--bin", target.name], root }];
      }
      return [];
    }),
  );
}

function workspaceTargets() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], { encoding: "utf8" }),
  );
  return moduleTargets(metadata.packages);
}

function moduleGraph({ pkg, select }) {
  return execFileSync(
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
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
  );
}

function main() {
  let failed = false;
  const version = execFileSync("cargo", ["modules", "--version"], { encoding: "utf8" });
  const wrongVersion = versionGap(version);
  if (wrongVersion !== null) {
    console.error(wrongVersion);
    process.exit(1);
  }
  const found = [];
  for (const target of workspaceTargets()) {
    const dot = moduleGraph(target);
    const gap = graphGap(dot, target.root);
    if (gap !== null) {
      failed = true;
      console.error(`${target.name}: ${gap}`);
      continue;
    }
    const cycles = findCycles(parseUses(dot), target.root);
    found.push(...cycles);
    const refused = cycles.filter((cycle) => !isAllowed(cycle));
    for (const cycle of cycles.filter((cycle) => isAllowed(cycle))) {
      console.log(`${target.name}: allowed: ${cycle.join(" <-> ")}`);
    }
    if (refused.length === 0) {
      console.log(`${target.name}: no module cycle`);
      continue;
    }
    failed = true;
    for (const cycle of refused) {
      console.error(`${target.name}: modules that import each other: ${cycle.join(" <-> ")}`);
    }
  }
  if (failed) {
    console.error(
      "Put the vocabulary they share in a leaf module both import (AGENTS.md, « Split by dependency too »).",
    );
  }
  for (const { modules } of unusedAllowed(found)) {
    failed = true;
    console.error(`allowed cycle no longer found, remove it from ALLOWED: ${modules.join(" <-> ")}`);
  }
  if (failed) {
    process.exit(1);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
