// ADR-0008: stable releases only. ADR-0040 makes one exception, `ort` and
// `ort-sys` at exactly 2.0.0-rc.15, for the wake word. This check reads the
// locked packages from `cargo metadata --locked` and fails on any other
// pre-release (a `-` before any `+` build metadata, SemVer 2.0.0 §9), and on
// the exception at another version.
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** The pre-releases ADR-0040 allows, by crate name. */
export const ALLOWED = new Map([
  ["ort", "2.0.0-rc.15"],
  ["ort-sys", "2.0.0-rc.15"],
]);

/** Whether a SemVer version is a pre-release. */
export function isPrerelease(version) {
  return version.split("+")[0].includes("-");
}

/** The pre-releases ADR-0040 does not allow among `packages`, `cargo metadata`'s. */
export function refusedPrereleases(packages) {
  return packages
    .filter(({ version }) => isPrerelease(version))
    .filter(({ name, version }) => ALLOWED.get(name) !== version)
    .map(({ name, version }) => `${name} ${version}`);
}

function main() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const refused = refusedPrereleases(metadata.packages);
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
