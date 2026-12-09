import assert from "node:assert/strict";
import test from "node:test";

import { channelForTag, channelForVersion, isAppVersion } from "./release-channel.mjs";

test("a stable version publishes on the live channel", () => {
  assert.deepEqual(channelForVersion("0.1.0"), {
    channel: "live",
    prerelease: false,
    updaterJson: "latest.json",
  });
  assert.deepEqual(channelForTag("v0.1.0"), {
    version: "0.1.0",
    channel: "live",
    prerelease: false,
    updaterJson: "latest.json",
  });
});

test("a beta version publishes on the beta channel, as a prerelease", () => {
  assert.deepEqual(channelForTag("v0.1.0-beta.1"), {
    version: "0.1.0-beta.1",
    channel: "beta",
    prerelease: true,
    updaterJson: "latest-beta.json",
  });
  assert.deepEqual(channelForTag("v12.34.56-beta.7"), {
    version: "12.34.56-beta.7",
    channel: "beta",
    prerelease: true,
    updaterJson: "latest-beta.json",
  });
});

test("only X.Y.Z and X.Y.Z-beta.N are app versions", () => {
  for (const version of ["1.0.0", "0.1.0-beta.1"]) {
    assert.equal(isAppVersion(version), true, version);
  }
  for (const version of ["0.1", "v0.1.0", "01.0.0", "0.1.0-alpha.1", "0.1.0-beta", "0.1.0-beta.0.1"]) {
    assert.equal(isAppVersion(version), false, version);
  }
});

test("a tag must be an app version with its v, and nothing else", () => {
  for (const tag of ["0.1.0", "v0.1", "v01.0.0", "v0.1.0-rc.1", "release-1", "v"]) {
    assert.throws(() => channelForTag(tag), /expected vX\.Y\.Z or vX\.Y\.Z-beta\.N/, tag);
  }
});
