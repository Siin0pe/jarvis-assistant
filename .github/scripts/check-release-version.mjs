// Checks the app version at the source: `[workspace.package] version` in
// `Cargo.toml`, `X.Y.Z` or `X.Y.Z-beta.N` (JAR-254), and no second `version`
// in `tauri.conf.json` (two numbers would drift). With a tag, the tag must be
// that version exactly, and a tag the beta channel cannot carry is refused.
//
// The CI runs it without a tag on every change; the release workflow runs it
// with the pushed tag before it builds anything (release.yml).
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { channelForTag, isAppVersion } from "./release-channel.mjs";

/**
 * The version of `[workspace.package]`, the one source of the app's version:
 * every crate inherits it and Tauri reads it when `tauri.conf.json` has none.
 * It is stable (`X.Y.Z`) on the live channel, or `X.Y.Z-beta.N` on the beta
 * one (JAR-254).
 */
export function workspaceVersion(cargoToml) {
  const section = cargoToml.match(/^\[workspace\.package\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m);
  const version = section?.[1].match(/^version\s*=\s*"([^"]*)"\s*$/m)?.[1];
  if (version === undefined) {
    throw new Error("Cargo.toml: no version in [workspace.package]");
  }
  if (!isAppVersion(version)) {
    throw new Error(
      `Cargo.toml: expected an X.Y.Z or X.Y.Z-beta.N version, got ${JSON.stringify(version)}`,
    );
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
  // A tag the beta channel cannot carry is refused here too (JAR-254).
  const tagged = channelForTag(tag).version;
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
    // The repository root, two folders above `.github/scripts/`.
    main(process.argv.slice(2), fileURLToPath(new URL("../../", import.meta.url)));
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
  }
}
