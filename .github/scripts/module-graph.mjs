// The cargo-modules graph both module checks read: its pinned version, the
// DOT parser, the targets it is asked for, and what makes a graph unreadable.
//
// A leaf: it imports no sibling (JAR-288, the `squares` model: vocabulary two
// modules share goes in a leaf both import). `check-module-cycles.mjs` and
// `check-crate-responsibilities.mjs` each carried a copy of the target list
// and the version rule before; the `cargo modules` call itself stays at each
// check's edge, since their options differ.

const USES = /^\s*"([^"]+)"\s*->\s*"([^"]+)"\s*\[label="uses"/;
const NODE = /^\s*"([^"]+)"\s*\[/;
const DIGRAPH = /^\s*digraph\s*\{/m;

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
 * message. A graph without a `digraph`, or with several modules and no
 * « uses » edge at all, is not « no cycle »: it is a graph the check could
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
