// Unused dependencies and feature isolation of the workspace (JAR-273).
//
// AGENTS.md asks that a dependency whose last use went is removed, and that a
// crate declares only the features it uses; the local CI checks both here,
// with the tools that already do them rather than a hand-written scan
// (AGENTS.md, « A library before code »).
//
// ## The tools compared (JAR-273, read on 2026-12-10)
//
// | Tool | Version | License | `rust-version` | How it looks | Known false positives or misses |
// | --- | --- | --- | --- | --- | --- |
// | cargo-machete | 0.10.1 | MIT | none declared; edition 2024, so Rust 1.85 or newer | reads the source text of `[dependencies]`, never builds | a dependency only a build script's `mod` or a macro names (README, « False positives »: list it in `package.metadata.cargo-machete.ignored`) |
// | cargo-udeps | 0.1.61 | MIT OR Apache-2.0 | none declared | builds the workspace on nightly (`-Z binary-dep-depinfo`, its `src/lib.rs`) | misses: a crate that std or another dependency already uses, and one only a doc-test uses (README, « Known bugs ») |
// | cargo-shear | 1.14.1 | MIT | 1.95, above this workspace's 1.94 | rust-analyzer's parser and `cargo metadata --all-features`, no build | a name a macro generates, unless `--expand` (nightly), and a reference in a file no module links keeps its dependency (README, « Limitations ») |
// | cargo-hack | 0.6.48 | Apache-2.0 OR MIT | 1.85, below this workspace's MSRV | builds each feature set | none to state: it finds no dependency, it builds |
//
// Maintenance and stability, from crates.io on 2026-12-10: cargo-machete
// 3.5 M downloads, 0.10.1 published 2026-11-16; cargo-udeps 1.55 M, 0.1.61
// published 2026-04-29 (seven months before this check, the least recently
// released of the four); cargo-shear 586 k, 1.14.1 published 2026-11-13, whose
// README says the tool is « feature-complete »; cargo-hack 2.1 M, 0.6.48
// published 2026-12-09. machete, udeps and hack are all 0.x, machete's own
// README calling it « fast (yet imprecise) »; shear is 1.x.
//
// Read: each tool's page on crates.io (`rust-version`, license, downloads,
// last release) and its README and source at the version above —
// [cargo-machete](https://github.com/bnjbvr/cargo-machete)'s README and
// `src/printers/json.rs`, `src/search_unused.rs`;
// [cargo-udeps](https://github.com/est31/cargo-udeps)'s README (« While
// compilation of this tool also works on Rust stable, it needs Rust nightly
// to actually run », « Known bugs »);
// [cargo-shear](https://github.com/Boshen/cargo-shear)'s README (its
// comparison with Cargo's own lints, « Limitations », « Configuration »);
// [cargo-hack](https://github.com/taiki-e/cargo-hack)'s README
// (« --each-feature »).
//
// Cargo's own `unused_dependencies` lint, which cargo-shear's README points
// at, is stable since Rust 1.100 (tested: it fails on
// `unused dependency 'dep'`), but it is not committed to `[lints.cargo]` for
// the reason docs/setup.md gives for `unused_workspace_dependencies`: the
// MSRV toolchain does not know the table (the 1.98 installed here warns
// « unused manifest key `lints.cargo` »). It also sees only the configuration
// actually built, and no `[dev-dependencies]` (cargo-shear's README,
// « Comparison with Cargo lints »), where machete's blind spot is the same.
//
// `cargo-machete` was kept because it detects unused dependencies without a
// nightly toolchain and without compiling the workspace, and releases no
// `rust-version`, so the MSRV toolchain builds it; `cargo-udeps` sees what
// the compiler saw, but needs nightly and a full build; `cargo-shear` also
// scans `[dev-dependencies]` and `[build-dependencies]` and stays on stable,
// but declares Rust 1.95, above this workspace's MSRV 1.94, so the documented
// `cargo install cargo-shear` cannot build it with the MSRV toolchain, and its
// other findings (misplaced dependencies, unlinked source files) belong to
// other checks. `cargo-hack` is kept for the feature matrix: it is not a
// dependency detector at all, and `--each-feature` is the one option that
// gives what AGENTS.md asks (a crate built with and without each feature).
//
// What the code below relies on: cargo-machete's JSON report carries
// `unused` and `ignored_used`, the second an `ignored` entry of
// `[package.metadata.cargo-machete]` that is actually used (ADR-0041 fails on
// an exception that no longer applies), and it leaves `[dev-dependencies]`
// and `[build-dependencies]` alone (its `search_unused.rs`, still a TODO), so
// the workspace's one build dependency (`syn`, used by `jarvis-protocol`'s
// build script) is outside this check. cargo-hack's `--each-feature` builds
// each crate that declares a feature with and without it (AGENTS.md,
// « Declare no feature on a `[workspace.dependencies]` entry »).
//
// Duplicate versions are not checked here: `cargo deny check bans` does it,
// `deny.toml` setting `multiple-versions = "deny"` with a reasoned `skip`
// list (JAR-273).
//
// `--no-dev-deps` is deliberately not passed to cargo-hack. It rewrites each
// Cargo.toml while it runs, which makes `--locked` fail (« cannot update the
// lock file »), and resolver 3 (this workspace's `resolver = "3"`) keeps the
// version-2 rule that a `cargo check` of the library does not activate a
// dev-dependency's features (Cargo book, « Feature resolver version 2 »),
// the leak the flag works around (cargo#4866).
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** Versions this check was written against; its output is parsed. */
export const MACHETE = "0.10.1";
export const HACK = "0.6.48";

/** What installs each tool, printed when it is missing or another release. */
const INSTALL = {
  "cargo-machete": `cargo install cargo-machete@${MACHETE} --locked`,
  "cargo-hack": `cargo install cargo-hack@${HACK} --locked`,
};

/** The last word of a `--version` line: `0.10.1` or `cargo-hack 0.6.48`. */
export function versionOf(output) {
  return String(output).trim().split(/\s+/).at(-1) ?? "";
}

/**
 * Why `output` does not report `expected`, or `null` when it does.
 *
 * @param {string} tool Name the report gives the tool.
 * @param {string} output What its `--version` printed.
 * @param {string} expected The version the check was written against.
 * @returns {string | null}
 */
export function versionMismatch(tool, output, expected) {
  const found = versionOf(output);
  if (found === expected) return null;
  return `${tool} ${found || "(no version)"} is not the checked ${expected}; run \`${INSTALL[tool] ?? "its install command"}\``;
}

/**
 * Parses cargo-machete's `--json` report, which must be an object.
 *
 * @param {string} output Its standard output.
 * @returns {Record<string, unknown>}
 */
export function parseMacheteOutput(output) {
  let report;
  try {
    report = JSON.parse(output);
  } catch (error) {
    throw new Error(`cargo-machete did not print JSON: ${error instanceof Error ? error.message : error}`);
  }
  if (report === null || typeof report !== "object" || Array.isArray(report)) {
    throw new Error("cargo-machete did not print a JSON object");
  }
  return report;
}

/**
 * The dependency findings of a cargo-machete report: a dependency no source
 * names, and an ignore that suppresses nothing.
 *
 * @param {Record<string, unknown>} report Parsed `--json` output.
 * @returns {string[]}
 */
export function unusedDependencies(report) {
  const crates = report?.crates ?? [];
  if (!Array.isArray(crates)) {
    throw new Error("cargo-machete's report has a `crates` that is not a list");
  }
  const found = [];
  for (const crate of crates) {
    const name = typeof crate?.package_name === "string" ? crate.package_name : "?";
    for (const key of ["unused", "unused_build", "ignored_used"]) {
      const declared = crate?.[key] ?? [];
      if (!Array.isArray(declared)) {
        throw new Error(`cargo-machete's report has a \`${key}\` that is not a list for ${name}`);
      }
      for (const dep of declared) {
        if (key === "ignored_used") {
          found.push(`${name}: ${dep} is in cargo-machete's ignored list but is used; remove the entry`);
        } else {
          found.push(`${name}: ${dep} is declared but no source names it`);
        }
      }
    }
  }
  return found;
}

/**
 * The workspace members that declare a feature, in `cargo metadata`'s order.
 *
 * A member that declares none is not passed to cargo-hack: `--each-feature`
 * would only repeat its default build. Throws on metadata without
 * `workspace_members`, so a report the check cannot read never passes as
 * « nothing to check ».
 *
 * @param {Record<string, unknown>} metadata Parsed `cargo metadata` output.
 * @returns {{ name: string, manifestPath: string }[]}
 */
export function featureCrates(metadata) {
  if (!Array.isArray(metadata?.workspace_members)) {
    throw new Error("cargo metadata has no `workspace_members` list");
  }
  if (!Array.isArray(metadata?.packages)) {
    throw new Error("cargo metadata has no `packages` list");
  }
  const members = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((pkg) => members.has(pkg.id))
    .filter((pkg) => pkg.features && typeof pkg.features === "object" && Object.keys(pkg.features).length > 0)
    .map((pkg) => ({ name: pkg.name, manifestPath: pkg.manifest_path }));
}

/** Runs a command with its streams inherited, unless its output is captured. */
function run(cmd, args, { capture = false } = {}) {
  const result = spawnSync(cmd, args, {
    encoding: "utf8",
    stdio: capture ? ["ignore", "pipe", "inherit"] : "inherit",
    // `cargo metadata` prints megabytes for this workspace.
    maxBuffer: 64 * 1024 * 1024,
    // `cargo` subcommands are `.cmd` shims on Windows, as in local-ci.mjs.
    shell: process.platform === "win32",
  });
  if (result.error) {
    throw new Error(`could not run ${cmd}: ${result.error.message}`);
  }
  return result;
}

/** The version a tool reports, failing on a tool that cannot run. */
function checkedVersion(tool, expected) {
  const result = run("cargo", [tool.slice("cargo-".length), "--version"], { capture: true });
  if (result.status !== 0) {
    throw new Error(`${tool} failed; run \`${INSTALL[tool]}\``);
  }
  const mismatch = versionMismatch(tool, result.stdout, expected);
  if (mismatch) throw new Error(mismatch);
}

function main() {
  checkedVersion("cargo-machete", MACHETE);
  checkedVersion("cargo-hack", HACK);

  const findings = [];

  // Unused dependencies first: it takes a second, and it needs no build.
  // `--skip vendor` keeps the vendored crates out (ADR-0042: they are not
  // members and are kept as upstream wrote them), `--skip-target-dir` the
  // build folder.
  const machete = run(
    "cargo",
    ["machete", "--json", "--skip-target-dir", "--skip", "vendor", "."],
    { capture: true },
  );
  if (machete.status === 2) {
    throw new Error("cargo-machete failed (exit code 2)");
  }
  findings.push(...unusedDependencies(parseMacheteOutput(machete.stdout)));

  // Feature isolation: each feature a crate declares, with and without the
  // default ones, and `--locked` so the check never rewrites Cargo.lock.
  const metadata = run("cargo", ["metadata", "--format-version", "1", "--locked"], { capture: true });
  if (metadata.status !== 0) {
    throw new Error("cargo metadata failed");
  }
  const crates = featureCrates(JSON.parse(metadata.stdout));
  for (const crate of crates) {
    console.log(`\n== each feature of ${crate.name}`);
    const result = run("cargo", ["hack", "check", "-p", crate.name, "--each-feature", "--locked"]);
    if (result.status !== 0) {
      findings.push(`${crate.name}: a feature combination does not build`);
    }
  }

  if (findings.length > 0) {
    throw new Error(`dependency check failed:\n- ${findings.join("\n- ")}`);
  }
  console.log(
    `\nno unused dependency; ${crates.length} crate(s) build with and without each feature: ${crates
      .map((crate) => crate.name)
      .join(", ")}`,
  );
}

const isDirectRun =
  process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (isDirectRun) {
  try {
    main();
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
