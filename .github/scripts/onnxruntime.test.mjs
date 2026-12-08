import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { RELEASE, fetchDll } from "./onnxruntime.mjs";

// A zip holding `onnxruntime-test/lib/onnxruntime.dll`, a line of text, given
// as a `data:` address so the tests reach no network.
const ARCHIVE =
  "UEsDBAoAAAAAAAOiiF1NUisaDwAAAA8AAAAkAAAAb25ueHJ1bnRpbWUtdGVzdC9saWIvb25ueHJ1bnRpbWUuZGxsbm90IGEgcmVhbCBETEwKUEsBAh4DCgAAAAAAA6KIXU1SKxoPAAAADwAAACQAAAAAAAAAAQAAAKSBAAAAAG9ubnhydW50aW1lLXRlc3QvbGliL29ubnhydW50aW1lLmRsbFBLBQYAAAAAAQABAFIAAABRAAAAAAA=";
const SMALL = {
  name: "onnxruntime-test",
  url: `data:application/zip;base64,${ARCHIVE}`,
  sha256: "a26c32696cac0b6e076a27a8b9a39303fe94eb47cb62cec31ed288230c5a69cc",
  dll: "onnxruntime-test/lib/onnxruntime.dll",
  dllSha256: "c925c1120855669a9c606c62b48dba81683d90a9256673426316073d52a49193",
};
const OTHER_DIGEST = "0".repeat(64);

async function inFolder(run) {
  const folder = await mkdtemp(join(tmpdir(), "onnxruntime-test-"));
  try {
    await run(folder);
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

test("the DLL of a checked archive is written, and nothing else stays", () =>
  inFolder(async (folder) => {
    const dll = await fetchDll(folder, SMALL);
    assert.equal(await readFile(dll, "utf8"), "not a real DLL\n");
    assert.deepEqual(await readdir(folder), ["onnxruntime.dll"]);
  }));

test("an archive with another SHA-256 is refused", () =>
  inFolder(async (folder) => {
    await assert.rejects(
      fetchDll(folder, { ...SMALL, sha256: OTHER_DIGEST }),
      new RegExp(`SHA-256 ${SMALL.sha256}, expected ${OTHER_DIGEST}`),
    );
    assert.deepEqual(await readdir(folder), []);
  }));

test("a DLL with another SHA-256 is refused, though its archive is right", () =>
  inFolder(async (folder) => {
    await assert.rejects(
      fetchDll(folder, { ...SMALL, dllSha256: OTHER_DIGEST }),
      new RegExp(`SHA-256 ${SMALL.dllSha256}, expected ${OTHER_DIGEST}`),
    );
    assert.equal(existsSync(join(folder, "onnxruntime.dll")), false);
  }));

test("a DLL already there with another SHA-256 is replaced", () =>
  inFolder(async (folder) => {
    await writeFile(join(folder, "onnxruntime.dll"), "someone else's");
    const dll = await fetchDll(folder, SMALL);
    assert.equal(await readFile(dll, "utf8"), "not a real DLL\n");
  }));

test("the ONNX Runtime release is Microsoft's 1.31.0, checked by SHA-256", () => {
  assert.equal(
    RELEASE.url,
    "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/onnxruntime-win-x64-1.31.0.zip",
  );
  assert.match(RELEASE.sha256, /^[0-9a-f]{64}$/);
  assert.equal(RELEASE.dll, "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll");
  assert.match(RELEASE.dllSha256, /^[0-9a-f]{64}$/);
});
