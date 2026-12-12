import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import { TEST_ARCHIVES, VERSION, archiveFor } from "./sherpa-onnx.mjs";

test("picks the static archive of each system Jarvis targets", () => {
  const windows = `sherpa-onnx-v${VERSION}-win-x64-static-MD-Release-lib`;
  assert.equal(
    archiveFor("win32", "x64").url,
    `https://github.com/k2-fsa/sherpa-onnx/releases/download/v${VERSION}/${windows}.tar.bz2`,
  );
  assert.equal(archiveFor("linux", "x64").name, `sherpa-onnx-v${VERSION}-linux-x64-static-lib`);
  assert.equal(archiveFor("darwin", "arm64").name, `sherpa-onnx-v${VERSION}-osx-arm64-static-lib`);
  for (const [platform, arch] of [["win32", "x64"], ["linux", "x64"], ["darwin", "arm64"]]) {
    assert.match(archiveFor(platform, arch).sha256, /^[0-9a-f]{64}$/);
  }
});

test("refuses a system Jarvis does not target", () => {
  assert.throws(() => archiveFor("darwin", "x64"), /no sherpa-onnx static libraries for darwin x64/);
  assert.throws(() => archiveFor("linux", "arm64"), /no sherpa-onnx static libraries/);
});

test("a voice archive of the tests is the one models.lock names", async () => {
  const manifest = await readFile(new URL("../../models.lock", import.meta.url), "utf8");
  for (const archive of TEST_ARCHIVES) {
    // The same address and digest as the manifest's entry, so the tests
    // load the voice Jarvis ships.
    assert.ok(manifest.includes(`url = "${archive.url}"`), archive.url);
    assert.ok(manifest.includes(`sha256 = "${archive.sha256}"`), archive.sha256);
    assert.ok(manifest.includes(`id = "${archive.name}"`), archive.name);
  }
});
