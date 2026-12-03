import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const STABLE_VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

function parseVersion(version, packageName) {
  if (typeof version !== "string" || !STABLE_VERSION.test(version)) {
    throw new Error(`${packageName}: expected a stable x.y.z version, got ${JSON.stringify(version)}`);
  }

  const [major, minor, patch] = version.split(".").map(Number);
  return { major, minor, patch, raw: version };
}

function cargoVersion(metadata, packageName) {
  const matches = metadata.packages.filter((candidate) => candidate.name === packageName);
  if (matches.length !== 1) {
    throw new Error(`${packageName}: expected one Cargo package, found ${matches.length}`);
  }
  return parseVersion(matches[0].version, packageName);
}

function npmVersion(packageLock, packageName) {
  const candidate = packageLock.packages[`node_modules/${packageName}`];
  if (!candidate) {
    throw new Error(`${packageName}: missing from package-lock.json`);
  }
  return parseVersion(candidate.version, packageName);
}

function minor(version) {
  return `${version.major}.${version.minor}`;
}

function checkMinorVersion(errors, cargoMetadata, packageLock, npmPackageName) {
  const rust = cargoVersion(cargoMetadata, "tauri");
  const npm = npmVersion(packageLock, npmPackageName);
  if (minor(rust) !== minor(npm)) {
    errors.push(
      `tauri ${rust.raw} and ${npmPackageName} ${npm.raw} must have the same minor version`,
    );
  }
}

function checkPluginVersions(errors, cargoMetadata, packageLock) {
  const npmPluginNames = Object.keys(packageLock.packages)
    .filter((path) => path.startsWith("node_modules/@tauri-apps/plugin-"))
    .map((path) => path.slice("node_modules/".length));

  for (const npmPluginName of npmPluginNames) {
    const cargoPluginName = `tauri-${npmPluginName.slice("@tauri-apps/".length)}`;
    const rust = cargoVersion(cargoMetadata, cargoPluginName);
    const npm = npmVersion(packageLock, npmPluginName);
    if (rust.raw !== npm.raw) {
      errors.push(
        `${cargoPluginName} ${rust.raw} and ${npmPluginName} ${npm.raw} must have the exact same version`,
      );
    }
  }

  return npmPluginNames;
}

export function checkTauriVersions({ cargoMetadata, packageLock }) {
  if (!Array.isArray(cargoMetadata?.packages)) {
    throw new Error("cargo metadata: expected a packages array");
  }
  if (!packageLock?.packages || typeof packageLock.packages !== "object") {
    throw new Error("package-lock.json: expected a packages object");
  }

  const errors = [];
  checkMinorVersion(errors, cargoMetadata, packageLock, "@tauri-apps/api");
  checkMinorVersion(errors, cargoMetadata, packageLock, "@tauri-apps/cli");
  const plugins = checkPluginVersions(errors, cargoMetadata, packageLock);

  if (errors.length > 0) {
    throw new Error(`Tauri version alignment failed:\n- ${errors.join("\n- ")}`);
  }

  return ["@tauri-apps/api", "@tauri-apps/cli", ...plugins];
}

function main() {
  const cargoMetadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const packageLockPath = fileURLToPath(new URL("../../package-lock.json", import.meta.url));
  const packageLock = JSON.parse(readFileSync(packageLockPath, "utf8"));
  const checked = checkTauriVersions({ cargoMetadata, packageLock });
  console.log(`Tauri versions aligned: ${checked.join(", ")}`);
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
