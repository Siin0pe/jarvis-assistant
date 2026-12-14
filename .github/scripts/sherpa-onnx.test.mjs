import assert from "node:assert/strict";
import test from "node:test";

import { VERSION, archiveFor } from "./sherpa-onnx.mjs";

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
