import assert from "node:assert/strict";
import test from "node:test";

import { RELEASE } from "./onnxruntime.mjs";

test("the ONNX Runtime release is Microsoft's 1.31.0, checked by SHA-256", () => {
  assert.equal(
    RELEASE.url,
    "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/onnxruntime-win-x64-1.31.0.zip",
  );
  assert.match(RELEASE.sha256, /^[0-9a-f]{64}$/);
  assert.equal(RELEASE.dll, "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll");
  assert.match(RELEASE.dllSha256, /^[0-9a-f]{64}$/);
});
