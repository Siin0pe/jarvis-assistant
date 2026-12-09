import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const STABLE_VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const RELEASE_TAG = /^v(.+)$/;

/**
 * The version of `[workspace.package]`, the one source of the app's version:
 * every crate inherits it and Tauri reads it when `tauri.conf.json` has none.
 */
export function workspaceVersion(cargoToml) {
  const section = cargoToml.match(/^\[workspace\.package\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m);
  const version = section?.[1].match(/^version\s*=\s*"([^"]*)"\s*$/m)?.[1];
  if (version === undefined) {
    throw new Error("Cargo.toml: no version in [workspace.package]");
  }
  if (!STABLE_VERSION.test(version)) {
    throw new Error(`Cargo.toml: expected a stable x.y.z version, got ${JSON.stringify(version)}`);
  }
  return version;
}

/**
 * Checks the release inputs and returns the version.
 *
 * `tauri.conf.json` must not carry a `version`: two numbers would drift, and
 * the tag would be compared with only one of them. Without a `tag`, only the
 * source itself is checked (the CI does it on every change).
 */
export function checkRelease({ tag, cargoToml, tauriConfig }) {
  const version = workspaceVersion(cargoToml);
  if (Object.hasOwn(tauriConfig, "version")) {
    throw new Error(
      "tauri.conf.json: remove `version`, the app version is the one of [workspace.package] in Cargo.toml",
    );
  }
  if (tag === undefined) {
    return version;
  }
  const tagged = RELEASE_TAG.exec(tag)?.[1];
  if (tagged === undefined || !STABLE_VERSION.test(tagged)) {
    throw new Error(`tag ${JSON.stringify(tag)}: expected vX.Y.Z, a stable version`);
  }
  if (tagged !== version) {
    throw new Error(
      `tag ${tag} does not match the app version ${version} of Cargo.toml: bump [workspace.package] version, merge it, then tag that commit`,
    );
  }
  return version;
}

function main(args, root) {
  const [tag] = args;
  const version = checkRelease({
    tag,
    cargoToml: readFileSync(resolve(root, "Cargo.toml"), "utf8"),
    tauriConfig: JSON.parse(
      readFileSync(resolve(root, "crates/jarvis-shell/src-tauri/tauri.conf.json"), "utf8"),
    ),
  });
  console.log(version);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main(process.argv.slice(2), resolve(fileURLToPath(import.meta.url), "../../.."));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
