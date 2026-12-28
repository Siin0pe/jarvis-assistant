// ADR-0008: stable releases only. ADR-0042 makes one exception, the
// vendored `ptts` at exactly 0.4.0-rc.3, for Pocket TTS. This check reads the
// locked Cargo packages from `cargo metadata --locked` and every direct npm
// dependency declared in the root and workspace `package.json` files (at its
// locked version in `package-lock.json`), and fails on any other pre-release
// (a `-` before any `+` build metadata, SemVer 2.0.0 §9), on a direct npm
// dependency missing from `package-lock.json`, on the exception at another
// version, and on an exception no longer locked (the crate left, or moved to a
// stable release): the exception then ends, and its entry here goes. The
// workspace's own Cargo packages are not dependencies: their version is the
// app's, `X.Y.Z-beta.N` on the beta channel (ADR-0066), and this check leaves
// them alone.
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { cargoMetadata } from "./cargo-metadata.mjs";

const NPM_DEPENDENCY_SECTIONS = [
  "dependencies",
  "devDependencies",
  "optionalDependencies",
  "peerDependencies",
];

/** The pre-releases ADR-0042 allows, by crate name. */
export const ALLOWED = new Map([
  // ADR-0042: the xn-ptts fork vendored in `vendor/xn-ptts/` for Pocket TTS,
  // at the version its commit carries.
  ["ptts", "0.4.0-rc.3"],
]);

/** Whether a SemVer version is a pre-release. */
export function isPrerelease(version) {
  return version.split("+")[0].includes("-");
}

/**
 * The pre-releases ADR-0040 does not allow among `packages`, `cargo metadata`'s,
 * leaving out the workspace's own packages (their version is the app's, and a
 * beta tag makes it a pre-release).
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

/**
 * Resolves the locked entry of a direct npm dependency, checking the
 * workspace's own `node_modules` first and then the root's.
 */
function lockedNpmEntry(packages, dir, name) {
  if (dir) {
    const local = packages[`${dir}/node_modules/${name}`];
    if (local !== undefined) return local;
  }
  return packages[`node_modules/${name}`];
}

/**
 * The direct npm dependencies declared in `manifests` (`{ dir, manifest }[]`,
 * root and workspaces) whose locked version in `packageLock` is a pre-release.
 * Throws if `packageLock` is malformed or a direct dependency is missing from
 * the lockfile.
 */
export function refusedNpmPrereleases(manifests, packageLock) {
  if (!packageLock?.packages || typeof packageLock.packages !== "object") {
    throw new Error("package-lock.json: expected a packages object");
  }
  const { packages } = packageLock;
  const workspaceDirs = new Set(manifests.map(({ dir }) => dir).filter((dir) => dir.length > 0));
  const missing = [];
  const refused = [];
  const seen = new Set();

  for (const { dir, manifest } of manifests) {
    const label = dir ? `${dir}/package.json` : "package.json";
    for (const section of NPM_DEPENDENCY_SECTIONS) {
      const deps = manifest?.[section];
      if (!deps || typeof deps !== "object") continue;
      for (const name of Object.keys(deps)) {
        const entry = lockedNpmEntry(packages, dir, name);
        if (!entry || typeof entry !== "object") {
          missing.push(`${name} (${label})`);
          continue;
        }
        if (entry.link === true && typeof entry.resolved === "string" && workspaceDirs.has(entry.resolved)) {
          continue;
        }
        if (typeof entry.version !== "string" || entry.version.length === 0) {
          missing.push(`${name} (${label})`);
          continue;
        }
        if (isPrerelease(entry.version)) {
          const item = `${name} ${entry.version}`;
          if (!seen.has(item)) {
            seen.add(item);
            refused.push(item);
          }
        }
      }
    }
  }

  if (missing.length > 0) {
    throw new Error(`direct npm dependencies missing from package-lock.json:\n- ${missing.join("\n- ")}`);
  }
  return refused;
}

/** Reads the root `package.json`, every declared workspace `package.json`, and `package-lock.json`. */
export function readNpmState(repoRoot) {
  const rootManifest = JSON.parse(readFileSync(join(repoRoot, "package.json"), "utf8"));
  const manifests = [{ dir: "", manifest: rootManifest }];
  if (Array.isArray(rootManifest.workspaces)) {
    for (const raw of rootManifest.workspaces) {
      if (typeof raw !== "string" || /[*?[\]]/.test(raw)) {
        throw new Error(`unsupported workspace entry in package.json: ${JSON.stringify(raw)}`);
      }
      const dir = raw.replaceAll("\\", "/").replace(/^\/+|\/+$/g, "");
      const manifest = JSON.parse(readFileSync(join(repoRoot, dir, "package.json"), "utf8"));
      manifests.push({ dir, manifest });
    }
  }
  const packageLock = JSON.parse(readFileSync(join(repoRoot, "package-lock.json"), "utf8"));
  return { manifests, packageLock };
}

function main() {
  const metadata = cargoMetadata({ locked: true });
  const unused = unusedExceptions(metadata.packages);
  if (unused.length > 0) {
    throw new Error(
      `pre-release exceptions no longer locked, remove them (and record the end of ADR-0040):\n- ${unused.join("\n- ")}`,
    );
  }
  const repoRoot = fileURLToPath(new URL("../..", import.meta.url));
  const { manifests, packageLock } = readNpmState(repoRoot);
  const refused = [
    ...refusedPrereleases(metadata.packages, metadata.workspace_members),
    ...refusedNpmPrereleases(manifests, packageLock),
  ];
  if (refused.length > 0) {
    throw new Error(
      `pre-releases outside the exceptions of ADR-0040 and ADR-0042 (ADR-0008: stable releases only):\n- ${refused.join("\n- ")}`,
    );
  }
  console.log(`no pre-release (Cargo or direct npm) but those of ADR-0040 and ADR-0042: ${[...ALLOWED].map(([n, v]) => `${n} ${v}`).join(", ")}`);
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
