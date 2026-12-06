// ADR-0008: stable releases only. ADR-0040 makes one exception, `ort` and
// `ort-sys` at exactly 2.0.0-rc.15, for the wake word. This check reads
// Cargo.lock and fails on any other pre-release (a `-` before any `+` build
// metadata, SemVer 2.0.0 §9), and on the exception at another version.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** The pre-releases ADR-0040 allows, by crate name. */
export const ALLOWED = new Map([
  ["ort", "2.0.0-rc.15"],
  ["ort-sys", "2.0.0-rc.15"],
]);

/** Each `[[package]]` of a Cargo.lock: its name and version. */
export function lockedPackages(lockText) {
  const packages = [];
  for (const block of lockText.split(/^\[\[package\]\]$/m).slice(1)) {
    const name = block.match(/^name = "([^"]+)"$/m)?.[1];
    const version = block.match(/^version = "([^"]+)"$/m)?.[1];
    if (!name || !version) {
      throw new Error(`a Cargo.lock package without a name or version:\n${block.trim()}`);
    }
    packages.push({ name, version });
  }
  return packages;
}

/** Whether a SemVer version is a pre-release. */
export function isPrerelease(version) {
  return version.split("+")[0].includes("-");
}

/** The pre-releases of `packages` ADR-0040 does not allow. */
export function refusedPrereleases(packages) {
  return packages
    .filter(({ version }) => isPrerelease(version))
    .filter(({ name, version }) => ALLOWED.get(name) !== version)
    .map(({ name, version }) => `${name} ${version}`);
}

function main() {
  const lockPath = fileURLToPath(new URL("../../Cargo.lock", import.meta.url));
  const refused = refusedPrereleases(lockedPackages(readFileSync(lockPath, "utf8")));
  if (refused.length > 0) {
    throw new Error(
      `pre-releases outside ADR-0040's exception (ADR-0008: stable releases only):\n- ${refused.join("\n- ")}`,
    );
  }
  console.log(`no pre-release but ADR-0040's: ${[...ALLOWED].map(([n, v]) => `${n} ${v}`).join(", ")}`);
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
