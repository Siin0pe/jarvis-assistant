// A tag names the update channel of its release (ADR-0066). `vX.Y.Z-beta.N`
// publishes on the beta channel, as a prerelease, with `latest-beta.json`;
// `vX.Y.Z` publishes on the live channel, with `latest.json`. The caller
// writes the values as the workflow's step outputs.

import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** An app version: `X.Y.Z`, or `X.Y.Z-beta.N` for the beta channel. */
const SEMVER = String.raw`(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)`;
const BETA = String.raw`(?:-beta\.(?:0|[1-9]\d*))?`;
const VERSION = new RegExp(`^${SEMVER}${BETA}$`);
const TAG = new RegExp(`^v${SEMVER}${BETA}$`);

/** Whether `version` is an app version, stable or beta. */
export function isAppVersion(version) {
  return VERSION.test(version);
}

/**
 * The channel of `version`: its name, whether the release is a prerelease and
 * the update file it names.
 */
export function channelForVersion(version) {
  if (!isAppVersion(version)) {
    throw new Error(
      `version ${JSON.stringify(version)}: expected X.Y.Z or X.Y.Z-beta.N`,
    );
  }
  const beta = version.includes("-beta.");
  return {
    channel: beta ? "beta" : "live",
    prerelease: beta,
    updaterJson: beta ? "latest-beta.json" : "latest.json",
  };
}

/** The channel of a release tag, and the version it carries. */
export function channelForTag(tag) {
  if (!TAG.test(tag)) {
    throw new Error(`tag ${JSON.stringify(tag)}: expected vX.Y.Z or vX.Y.Z-beta.N`);
  }
  return { version: tag.slice(1), ...channelForVersion(tag.slice(1)) };
}

function main(tag) {
  if (tag === undefined) {
    throw new Error("usage: release-channel.mjs vX.Y.Z[-beta.N]");
  }
  const { version, channel, prerelease, updaterJson } = channelForTag(tag);
  console.log(`version=${version}`);
  console.log(`channel=${channel}`);
  console.log(`prerelease=${prerelease}`);
  console.log(`updaterJson=${updaterJson}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    main(process.argv[2]);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
