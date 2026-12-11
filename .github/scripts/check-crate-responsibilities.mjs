// Fails when a module uses an outside crate that is not its responsibility
// (docs/rules/code.md, « Edges hold the outside »: `rusqlite` only under `database/`,
// `sherpa-onnx` in the voice's engine modules, `tauri` in the shell's plugin
// modules), and when an entry of `RESPONSIBILITIES` or `PENDING` no longer
// applies: an exception that no longer applies is removed, as `#[expect]`
// reports a lint that no longer fires (ADR-0041).
//
// The graph comes from cargo-modules 0.28.0, already installed for
// check-module-cycles.mjs: `cargo modules dependencies` keeps external items
// unless `--no-externs` is given (its `--help`: « Filter out extern items
// from extern crates from graph »), and a module or item it keeps has a
// `uses` edge to the external type, trait, function or macro it names. This
// script attributes each edge to the nearest module that holds the item, so
// `rusqlite::Connection` in `database::history::load` counts against
// `database::history`.
//
// What cargo-modules reads, from its source (`src/graph/builder.rs`, 0.28.0):
// a module's scope (its `use` imports and declarations) and the types of a
// function's parameters and return, a struct's fields and an enum's variants.
// It does not read a path inside a function body. A crate named only by a
// fully qualified path in a body is therefore invisible: `dbus` was missed
// this way in `priority/linux.rs`, so that module imports `Connection` and the
// check sees it. A crate used that way again would pass unseen; the map's
// entries are checked for use, and a new module is expected to import what it
// uses (the project's style). Code behind `#[cfg(test)]` is not read either,
// as the tests are not the library's edges. `libc` is not resolved at all by
// cargo-modules 0.28.0 on this workspace, even when a module imports it (its
// `jarvis-process` use left no edge), and `windows-sys` was not resolved in a
// Windows-target analysis either, so neither is in the map.
//
// Linux and Windows run this check in CI (`rust-linux` and `rust`); macOS is
// out of CI (ADR-0069, JAR-256), so an entry that names macOS is checked only
// when someone runs the script there.
//
// The other tools were read before writing this script, and none answered:
// - clippy's `disallowed_types` and `disallowed_methods` are configured by a
//   type or method path and apply to the whole crate, with no module
//   condition (Clippy's lint list, `disallowed_types`: « Checks for any
//   reference to the given types in the code »; `clippy.toml` also has no
//   per-module setting).
// - `cargo deny`'s `bans` check denies a crate for the whole dependency
//   graph, not a module (cargo-deny, « bans »: « deny (or allow) specific
//   crates »).
// - `archunit` 0.0.6 (2026-12-07) can restrict the external crates a file
//   depends on (`depend_on_external_modules`, its README), but its subject is
//   a file, not a module: the map would name file globs, and the module each
//   file holds would have to be kept in step by hand. It runs as a
//   `cargo test` in each package (a dev-dependency and a test file per crate),
//   and it reports an empty selector, not an allowed crate that no longer
//   appears in the file; this check needs the latter (ADR-0041). Its
//   `#[path]` handling, which this workspace uses, was not checked further.
// - `cargo-layers` 0.1.0 (2026-11-12, 33 downloads) is the closest: its
//   `[package.metadata.layers] restrict` lists paths only some modules may
//   name. It was not taken: 0.1.0 of a three-week-old crate, one package's
//   library or its only binary (README, « What the check reads ») where this
//   workspace has packages with a library and a binary, rules only for
//   modules the crate root declares, no report for a rule that no longer
//   applies (ADR-0041 requires one), and it refuses a module declared with
//   `#[path]` (`Error::PathAttribute` in its `src/lib.rs`), which
//   `jarvis-voice`'s `priority` uses for its per-system file.
//
// The map is not every dependency: `serde`, `tokio` and the other vocabulary
// and format crates name no outside world and are free everywhere (AGENTS.md,
// « Edges hold the outside »). A crate that reaches outside (network, disk,
// database, sound, GPU, OS, window) is listed with the modules that own it;
// the first use of one anywhere else fails this check, in every package.
//
// The map itself (`RESPONSIBILITIES`, `PENDING`) is in
// `check-crate-responsibilities/responsibilities.mjs`, a leaf; it moved there
// when this file passed 500 lines (JAR-288).

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import { cargoMetadata } from "./cargo-metadata.mjs";
import { graphGap, moduleTargets, versionGap } from "./module-graph.mjs";
import { PENDING, RESPONSIBILITIES } from "./check-crate-responsibilities/responsibilities.mjs";

export { PENDING, RESPONSIBILITIES };

const NODE = /^\s*"([^"]+)"\s*\[label="([^"]*)"/;
const EXTERNAL = /label="external [^|]*\|([^"]+)"/;
const MODULE = /label="[^"]*\bmod\|/;
const CRATE = /label="crate\|/;
const USES = /^\s*"([^"]+)"\s*->\s*"([^"]+)"\s*\[label="uses"/;

/** Whether `module` is `owner` or a module under it. */
function within(module, owner) {
  return module === owner || module.startsWith(`${owner}::`);
}

/**
 * Whether `entry` allows a use in `module`: its module and the modules under
 * it, unless `exact` says the root file alone (the shell's `lib.rs` uses
 * `tauri` to build the application; its modules each have their own entry).
 */
function covered(module, entry) {
  return entry.exact === true ? module === entry.module : within(module, entry.module);
}

/**
 * The external-crate uses of one target's `dot` graph, as
 * `{ pkg, module, crate }`, one entry per module and crate. `pkg` is the
 * workspace package and `workspaceCrates` the other workspace crates, whose
 * items are not outside. An edge from an item counts against the nearest
 * module that holds it; the crate root counts as a module of its own.
 */
export function parseExternalUses(dot, pkg, workspaceCrates = []) {
  const external = new Set();
  const modules = new Set();
  for (const line of dot.split("\n")) {
    const node = NODE.exec(line);
    if (node === null) continue;
    if (EXTERNAL.test(line)) {
      external.add(node[1]);
    } else if (MODULE.test(line) || CRATE.test(line)) {
      modules.add(node[1]);
    }
  }

  const known = new Set(workspaceCrates);
  const uses = new Map();
  for (const line of dot.split("\n")) {
    const edge = USES.exec(line);
    if (edge === null) continue;
    const [from, to] = [edge[1], edge[2]];
    if (!external.has(to)) continue;
    const crate = to.split("::")[0];
    if (known.has(crate)) continue;
    let module = null;
    for (const candidate of modules) {
      if (within(from, candidate) && (module === null || candidate.length > module.length)) {
        module = candidate;
      }
    }
    if (module === null) continue;
    uses.set(`${module}\t${crate}`, { pkg, module, crate });
  }
  return [...uses.values()].sort((a, b) =>
    a.module.localeCompare(b.module) || a.crate.localeCompare(b.crate),
  );
}

/**
 * The uses of `uses` that no entry of `responsibilities` allows and no entry
 * of `pending` excuses, as messages. An allowed module covers the modules
 * under it; a use of a crate the package may not use at all is refused too.
 */
export function violations(uses, responsibilities = RESPONSIBILITIES, pending = PENDING) {
  const found = [];
  const mapped = new Set([...responsibilities, ...pending].map((entry) => entry.crate));
  for (const use of uses) {
    if (!mapped.has(use.crate)) continue;
    const matches = (entry) =>
      entry.pkg === use.pkg && entry.crate === use.crate && covered(use.module, entry);
    if (responsibilities.some(matches) || pending.some(matches)) continue;
    const owners = responsibilities
      .filter((entry) => entry.pkg === use.pkg && entry.crate === use.crate)
      .map((entry) => entry.module);
    if (owners.length > 0) {
      found.push(
        `${use.pkg}: ${use.module} uses ${use.crate}, which belongs to ${owners.join(", ")}: move the use there (docs/rules/code.md, « Edges hold the outside »)`,
      );
    } else {
      found.push(
        `${use.pkg}: ${use.module} uses ${use.crate}, which no module of this crate may use: add the module that owns it to RESPONSIBILITIES, or remove the use`,
      );
    }
  }
  return found;
}

/**
 * The name this check uses for the running system (`windows`, `linux`,
 * `macos`), from Node's `process.platform`. A responsibility that names the
 * systems it applies to is skipped elsewhere: `jarvis-shell`'s Windows
 * modules are absent from a Linux graph, and the Windows CI checks them there.
 */
export function nodePlatform(platform = process.platform) {
  if (platform === "win32" || platform === "windows") return "windows";
  if (platform === "darwin" || platform === "macos") return "macos";
  return "linux";
}

/**
 * The `responsibilities` and `pending` entries that do not apply here, as
 * messages: an unknown package, a module the package does not declare on this
 * system, or an entry no use matches. `platforms` on an entry limits it to
 * the systems where its module is built.
 */
export function staleEntries(
  uses,
  modulesByPkg,
  responsibilities = RESPONSIBILITIES,
  pending = PENDING,
  here = nodePlatform(),
) {
  const found = [];
  const check = (entry, says) => {
    if (entry.platforms !== undefined && !entry.platforms.includes(here)) return;
    const modules = modulesByPkg.get(entry.pkg);
    if (modules === undefined) {
      found.push(`${entry.pkg}: no workspace package has this name (${says} entry for ${entry.crate})`);
      return;
    }
    if (!modules.has(entry.module)) {
      found.push(
        `${entry.pkg}: no module ${entry.module} for the ${says} entry of ${entry.crate} on ${here}: fix or remove the entry`,
      );
      return;
    }
    const used = uses.some(
      (use) => use.pkg === entry.pkg && use.crate === entry.crate && covered(use.module, entry),
    );
    if (!used) {
      found.push(
        `${entry.pkg}: ${entry.module} is listed ${says} for ${entry.crate} but does not use it: remove the entry`,
      );
    }
  };
  for (const entry of responsibilities) check(entry, "in RESPONSIBILITIES");
  for (const entry of pending) check(entry, "in PENDING");
  return found;
}

/** The library and binary targets of the workspace, as cargo-modules selects them. */
function workspaceTargets() {
  return moduleTargets(cargoMetadata({ noDeps: true }).packages);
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
      "--no-sysroot",
    ],
    { encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
  );
}

/** The modules a target declares, the crate root included. */
export function targetModules(dot) {
  const modules = new Set();
  for (const line of dot.split("\n")) {
    const node = NODE.exec(line);
    if (node === null) continue;
    if (MODULE.test(line) || CRATE.test(line)) modules.add(node[1]);
  }
  return modules;
}

/**
 * What is wrong with a target's `dot` graph when it declares no module at all:
 * `null` when it was read, else a message. A graph without modules would make
 * every entry look absent on this system and pass the check, so it fails
 * closed, as check-module-cycles.mjs does for an unreadable graph.
 */
export function modulesGap(dot) {
  if (targetModules(dot).size === 0) {
    return "cargo modules returned no module: check its version and options";
  }
  return null;
}

function main() {
  let failed = false;
  const version = execFileSync("cargo", ["modules", "--version"], { encoding: "utf8" });
  const wrongVersion = versionGap(version);
  if (wrongVersion !== null) {
    console.error(wrongVersion);
    process.exit(1);
  }
  const targets = workspaceTargets();
  // Every crate root of the workspace, the shell's library included, is
  // internal: only an item cargo-modules labels `external` is outside.
  const crates = [...new Set(targets.map((target) => target.root))];
  const uses = [];
  const modulesByPkg = new Map();
  for (const target of targets) {
    const dot = moduleGraph(target);
    const gap = graphGap(dot, target.root);
    if (gap !== null) {
      failed = true;
      console.error(`${target.name}: ${gap}`);
      continue;
    }
    const modules = modulesByPkg.get(target.pkg) ?? new Set();
    const empty = modulesGap(dot);
    if (empty !== null) {
      failed = true;
      console.error(`${target.name}: ${empty}`);
      continue;
    }
    for (const module of targetModules(dot)) modules.add(module);
    modulesByPkg.set(target.pkg, modules);
    uses.push(...parseExternalUses(dot, target.pkg, crates));
  }

  const found = [...violations(uses), ...staleEntries(uses, modulesByPkg)];
  for (const message of found) console.error(message);
  if (found.length > 0) failed = true;
  if (!failed) {
    const mapped = uses.filter((use) =>
      RESPONSIBILITIES.some((entry) => entry.crate === use.crate),
    );
    console.log(
      `${mapped.length} uses of an outside crate, ${RESPONSIBILITIES.length} responsibilities, ${PENDING.length} pending`,
    );
  }
  if (failed) {
    console.error(
      "Keep an outside crate in the module that owns it (docs/rules/code.md, « Edges hold the outside »).",
    );
    process.exit(1);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
