// The cargo-modules graph both module checks read: its pinned version, the
// DOT parser, the targets it is asked for, how they are asked for several at a
// time, and what makes a graph unreadable.
//
// A leaf: it imports no sibling, and both module checks read it; the
// `cargo modules` call stays at each check's edge, since their options differ.

import { availableParallelism } from "node:os";

const USES = /^\s*"([^"]+)"\s*->\s*"([^"]+)"\s*\[label="uses"/;
const NODE = /^\s*"([^"]+)"\s*\[/;
const DIGRAPH = /^\s*digraph\s*\{/m;
// cargo-modules 0.28.0 closes a graph with a line of its own, written last.
const CLOSED = /\n\}\s*$/;

/**
 * How many `cargo modules` analyses run at once: each loads the whole
 * workspace on one thread, and a public repository's GitHub runners have four
 * cores.
 */
export const ANALYSES = Math.min(4, availableParallelism());

/** The cargo-modules release CI installs, whose DOT the checks read. */
export const MODULES_VERSION = "0.28.0";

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
 * DOT the checks cannot read, which would pass every target silently.
 */
export function versionGap(output) {
  if (output.includes(MODULES_VERSION)) return null;
  return `cargo-modules ${MODULES_VERSION} is required (install: cargo install cargo-modules@${MODULES_VERSION} --locked), found ${output.trim() || "no version"}`;
}

/**
 * What is wrong with a target's `dot` graph: `null` when it was read, else a
 * message. A graph without a `digraph`, cut before its closing line, with
 * neither module nor edge, or with several modules and no « uses » edge at all, is not « no
 * cycle »: it is a graph the check could not read, and the check fails closed.
 */
export function graphGap(dot, root) {
  if (!DIGRAPH.test(dot)) {
    return "cargo modules returned no DOT digraph: check its version and options";
  }
  if (!CLOSED.test(dot)) {
    return "the DOT digraph is truncated: its closing line is missing";
  }
  const nodes = moduleNodes(dot);
  if (nodes.length === 0 && parseUses(dot).length === 0) {
    return "cargo modules returned no module: check its version and options";
  }
  const modules = nodes.filter((module) => module !== root);
  if (modules.length > 1 && parseUses(dot).length === 0) {
    return `${modules.length} modules but no "uses" edge at all: the DOT format changed (expected cargo-modules ${MODULES_VERSION})`;
  }
  return null;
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

/**
 * `call` on each of `items`, `limit` at a time, the results in the order of
 * `items`. The first runs alone: it builds the build scripts the others read.
 * A rejection starts no further call and, once those running have ended,
 * rejects with the first of them in the order of `items`.
 */
export async function inPool(items, call, limit = ANALYSES) {
  const results = new Array(items.length);
  const failures = new Map();
  let next = 0;
  async function one() {
    const index = next++;
    try {
      results[index] = await call(items[index]);
    } catch (error) {
      failures.set(index, error);
    }
  }
  async function worker() {
    while (next < items.length && failures.size === 0) await one();
  }
  if (items.length > 0) await one();
  await Promise.all(Array.from({ length: limit }, worker));
  if (failures.size > 0) throw failures.get(Math.min(...failures.keys()));
  return results;
}

/**
 * The DOT graph of each of `targets`, in their order, from `graphOf`, which
 * resolves to the `{ stdout, stderr }` of one `cargo modules` call. What each
 * call wrote on its error output is reported in the same order, never mixed
 * with another's. A call that fails rejects, named after its target.
 */
export async function readGraphs(targets, graphOf, report = console) {
  const outputs = await inPool(targets, async (target) => {
    try {
      return await graphOf(target);
    } catch (error) {
      // The message of a killed call does not say that it was killed.
      const killed = error.signal ? `killed by ${error.signal}: ` : "";
      throw new Error(`${target.name}: ${killed}${error.message}`, { cause: error });
    }
  });
  for (const { stderr } of outputs) {
    if (stderr) report.error(stderr.trimEnd());
  }
  return outputs.map(({ stdout }) => stdout);
}
