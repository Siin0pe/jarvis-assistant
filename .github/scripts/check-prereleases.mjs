// ADR-0008: stable releases only. ADR-0040 makes one exception, `ort` and
// `ort-sys` at exactly 2.0.0-rc.15, for the wake word; ADR-0042 another,
// the vendored `ptts` at exactly 0.4.0-rc.3, for Pocket TTS. This check reads the
// locked packages from `cargo metadata --locked` and fails on any other
// pre-release (a `-` before any `+` build metadata, SemVer 2.0.0 §9), on
// the exception at another version, and on an exception no longer locked
// (the crate left, or moved to a stable release): ADR-0040 then ends, and
// its entry here goes. The workspace's own packages are not dependencies:
// their version is the app's, `X.Y.Z-beta.N` on the beta channel (JAR-254),
// and this check leaves them alone.
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** The pre-releases ADR-0040 allows, by crate name. */
export const ALLOWED = new Map([
  ["ort", "2.0.0-rc.15"],
  ["ort-sys", "2.0.0-rc.15"],
  // ADR-0042: the xn-ptts fork vendored in `vendor/xn-ptts/` for Pocket TTS,
  // at the version its commit carries (the human's agreement of 2026-12-06).
  ["ptts", "0.4.0-rc.3"],
]);

/** Whether a SemVer version is a pre-release. */
export function isPrerelease(version) {
  return version.split("+")[0].includes("-");
}

/**
 * The pre-releases ADR-0040 does not allow among `packages`, `cargo metadata`'s,
 * leaving out the workspace's own packages (their version is the app's, and a
 * beta tag makes it a pre-release; JAR-254).
 */
export function refusedPrereleases(packages, workspaceMembers = []) {
  const own = new Set(workspaceMembers);
  return packages
    .filter(({ id }) => !own.has(id))
    .filter(({ version }) => isPrerelease(version))
    .filter(({ name, version }) => ALLOWED.get(name) !== version)
    .map(({ name, version }) => `${name} ${version}`);
}

/** The exceptions of `ALLOWED` that no package of `packages` matches. */
export function unusedExceptions(packages) {
  return [...ALLOWED]
    .filter(([name, version]) => !packages.some((pkg) => pkg.name === name && pkg.version === version))
    .map(([name, version]) => `${name} ${version}`);
}

function main() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const unused = unusedExceptions(metadata.packages);
  if (unused.length > 0) {
    throw new Error(
      `pre-release exceptions no longer locked, remove them (and record the end of ADR-0040):\n- ${unused.join("\n- ")}`,
    );
  }
  const refused = refusedPrereleases(metadata.packages, metadata.workspace_members);
  if (refused.length > 0) {
    throw new Error(
      `pre-releases outside the exceptions of ADR-0040 and ADR-0042 (ADR-0008: stable releases only):\n- ${refused.join("\n- ")}`,
    );
  }
  console.log(`no pre-release but those of ADR-0040 and ADR-0042: ${[...ALLOWED].map(([n, v]) => `${n} ${v}`).join(", ")}`);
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
