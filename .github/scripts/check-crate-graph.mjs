// Fails when a workspace crate depends on another it may not, and when an
// entry of `ALLOWED` or `ALLOWED_DEV` names a dependency that is gone: an
// exception that no longer applies is removed, as `#[expect]` reports a lint
// that no longer fires (ADR-0041).
//
// It makes the « Ports and adapters » rule of AGENTS.md a check: `jarvis-core`
// depends on `jarvis-protocol` only, an adapter never depends on the core, and
// the plugins share only the protocol and their helpers. Until JAR-289 a
// reviewer read `Cargo.toml` by hand (grid points P1 and P6, `squares` Q10).
//
// The graph is read from `cargo metadata --no-deps`, the manifests the build
// reads (Cargo reference, « cargo metadata »: `packages[].dependencies` with
// a `kind` of `null` for a normal dependency, `"dev"` or `"build"`). A
// dependency on a crate that is not a workspace member is not judged here:
// `cargo deny` judges those.
//
// The allowed edges are in `check-crate-graph/graph.mjs`, a leaf.

import { fileURLToPath } from "node:url";

import { cargoMetadata } from "./cargo-metadata.mjs";
import { ALLOWED, ALLOWED_DEV } from "./check-crate-graph/graph.mjs";

export { ALLOWED, ALLOWED_DEV };

/**
 * The dependencies between workspace crates, as `{ from, to, dev }`, one per
 * pair and kind. A normal and a build dependency are `dev: false`; a crate
 * that is both a normal and a development dependency counts as normal only.
 *
 * @param {Array<{ name: string, dependencies: Array<{ name: string, kind: string|null }> }>} packages
 */
export function workspaceEdges(packages) {
  const members = new Set(packages.map((pkg) => pkg.name));
  const edges = new Map();
  for (const pkg of packages) {
    for (const dependency of pkg.dependencies) {
      if (!members.has(dependency.name) || dependency.name === pkg.name) continue;
      const dev = dependency.kind === "dev";
      const key = `${pkg.name}\t${dependency.name}`;
      const known = edges.get(key);
      if (known === undefined || (known.dev && !dev)) {
        edges.set(key, { from: pkg.name, to: dependency.name, dev });
      }
    }
  }
  return [...edges.values()].sort(
    (a, b) => a.from.localeCompare(b.from) || a.to.localeCompare(b.to),
  );
}

/** The edges that no entry allows, as messages. */
export function violations(edges, allowed = ALLOWED, allowedDev = ALLOWED_DEV) {
  const found = [];
  for (const edge of edges) {
    const list = edge.dev ? [...allowedDev, ...allowed] : allowed;
    if (list.some((entry) => entry.from === edge.from && entry.to === edge.to)) continue;
    const kind = edge.dev ? "a development dependency" : "a dependency";
    const owners = allowed.filter((entry) => entry.from === edge.from).map((entry) => entry.to);
    found.push(
      `${edge.from} has ${kind} on ${edge.to}, which no entry allows (AGENTS.md, « Ports and adapters »)` +
        (owners.length > 0 ? `; it may use ${owners.join(", ")}` : "") +
        ": remove the dependency, or add the entry with its reason to check-crate-graph/graph.mjs",
    );
  }
  return found;
}

/** The entries whose dependency no longer exists, or names an unknown crate, as messages. */
export function staleEntries(edges, packages, allowed = ALLOWED, allowedDev = ALLOWED_DEV) {
  const members = new Set(packages.map((pkg) => pkg.name));
  const found = [];
  const check = (entry, list, dev) => {
    for (const name of [entry.from, entry.to]) {
      if (!members.has(name)) {
        found.push(`${list}: no workspace crate is named ${name} (entry ${entry.from} -> ${entry.to})`);
        return;
      }
    }
    const used = edges.some(
      (edge) => edge.from === entry.from && edge.to === entry.to && (dev ? edge.dev : !edge.dev),
    );
    if (!used) {
      found.push(
        `${list}: ${entry.from} no longer depends on ${entry.to}: remove the entry (ADR-0041)`,
      );
    }
  };
  for (const entry of allowed) check(entry, "ALLOWED", false);
  for (const entry of allowedDev) check(entry, "ALLOWED_DEV", true);
  return found;
}

function main() {
  const { packages } = cargoMetadata({ noDeps: true });
  const edges = workspaceEdges(packages);
  const found = [...violations(edges), ...staleEntries(edges, packages)];
  for (const message of found) console.error(message);
  if (found.length > 0) {
    console.error("Keep the crates' dependencies as the architecture draws them (docs/architecture.md).");
    process.exit(1);
  }
  const waiting = ALLOWED.filter((entry) => entry.confirm === true).length;
  console.log(
    `${edges.length} dependencies between ${packages.length} workspace crates, ${ALLOWED.length + ALLOWED_DEV.length} entries, ${waiting} to be confirmed by the human`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
