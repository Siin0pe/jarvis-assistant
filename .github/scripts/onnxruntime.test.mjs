import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { RELEASE, fetchFiles } from "./onnxruntime.mjs";
import { missingFiles } from "./onnxruntime/plan.mjs";
import { zipOf } from "./support/zip.mjs";

/** Serves `body` once per request and counts the requests it gets. */
async function serve(body) {
  let hits = 0;
  const server = createServer((_request, response) => {
    hits += 1;
    response.writeHead(200, { "content-length": body.length });
    response.end(body);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address();
  return {
    url: `http://127.0.0.1:${port}/${RELEASE.name}.zip`,
    hits: () => hits,
    close: () => new Promise((resolve, reject) => server.close((error) => (error ? reject(error) : resolve()))),
  };
}

/** The files of the release, as the archive built for the test holds them. */
const CONTENTS = {
  [RELEASE.files[0].name]: "the DLL",
  [RELEASE.files[1].name]: "MIT License",
  [RELEASE.files[2].name]: "THIRD PARTY SOFTWARE NOTICES AND INFORMATION",
};

/** A release whose archive `server` serves, with the digests of its contents. */
function testRelease(server, body) {
  return {
    ...RELEASE,
    url: server.url,
    sha256: createHash("sha256").update(body).digest("hex"),
    files: RELEASE.files.map((file) => ({
      ...file,
      sha256: createHash("sha256").update(CONTENTS[file.name]).digest("hex"),
    })),
  };
}

test("the ONNX Runtime release is Microsoft's archive of its version, checked by SHA-256", () => {
  assert.ok(RELEASE.url.startsWith("https://github.com/microsoft/onnxruntime/releases/download/"));
  assert.ok(RELEASE.url.includes(`/v${RELEASE.version}/`), RELEASE.url);
  assert.ok(RELEASE.url.endsWith(`/${RELEASE.name}.zip`), RELEASE.url);
  assert.ok(RELEASE.name.endsWith(`-${RELEASE.version}`), RELEASE.name);
  assert.match(RELEASE.sha256, /^[0-9a-f]{64}$/);
  for (const file of RELEASE.files) {
    assert.ok(file.entry.startsWith(`${RELEASE.name}/`), file.entry);
    assert.match(file.sha256, /^[0-9a-f]{64}$/);
    assert.match(file.variable, /^JARVIS_ORT_[A-Z_]+$/);
  }
});

test("the installer ships the DLL with its license and third-party notices", async () => {
  const config = JSON.parse(
    await readFile(new URL("../../crates/jarvis-shell/src-tauri/tauri.windows.conf.json", import.meta.url), "utf8"),
  );
  const resources = config.bundle.resources;
  assert.deepEqual(
    Object.keys(resources).sort(),
    RELEASE.files.map((file) => `resources/${file.name}`).sort(),
  );
  for (const file of RELEASE.files) {
    assert.equal(resources[`resources/${file.name}`], file.name);
  }
});

test("extracts every file of the archive and checks it, once", async () => {
  const body = zipOf(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
  const server = await serve(body);
  const folder = await mkdtemp(join(tmpdir(), "jarvis-ort-"));
  try {
    const release = testRelease(server, body);
    await fetchFiles(folder, release);
    for (const file of release.files) {
      assert.equal(await readFile(join(folder, file.name), "utf8"), CONTENTS[file.name], file.name);
    }
    assert.equal(server.hits(), 1);
    // Neither the archive nor what it was extracted into stays.
    assert.deepEqual((await readdir(folder)).sort(), release.files.map((file) => file.name).sort());
    // A cached folder is kept: nothing downloads again.
    await fetchFiles(folder, release);
    assert.equal(server.hits(), 1);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("a file is missing unless its digest is the release's", () => {
  const files = [
    { name: "a.dll", sha256: "11" },
    { name: "b.dll", sha256: "22" },
    { name: "c.txt", sha256: "33" },
  ];
  // `a` is there and right, `b` is there with another digest, `c` is absent.
  const digests = new Map([
    ["a.dll", "11"],
    ["b.dll", "00"],
  ]);
  assert.deepEqual(
    missingFiles(files, digests).map((file) => file.name),
    ["b.dll", "c.txt"],
  );
  assert.deepEqual(
    missingFiles(files, new Map(files.map((file) => [file.name, file.sha256]))),
    [],
  );
});

test("refuses a file whose digest is not the archive's", async () => {
  const body = zipOf(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
  const server = await serve(body);
  const folder = await mkdtemp(join(tmpdir(), "jarvis-ort-"));
  try {
    const release = testRelease(server, body);
    release.files[1] = { ...release.files[1], sha256: "0".repeat(64) };
    await assert.rejects(fetchFiles(folder, release), /SHA-256 .*, expected 0{64}/);
    assert.equal(existsSync(join(folder, release.files[1].name)), false);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("refuses an archive whose digest is not the release's", async () => {
  const body = zipOf(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
  const server = await serve(body);
  const folder = await mkdtemp(join(tmpdir(), "jarvis-ort-"));
  try {
    const release = { ...testRelease(server, body), sha256: "0".repeat(64) };
    await assert.rejects(fetchFiles(folder, release), /SHA-256 .*, expected 0{64}/);
    for (const file of release.files) {
      assert.equal(existsSync(join(folder, file.name)), false, file.name);
    }
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("replaces a cached file whose digest is wrong", async () => {
  const body = zipOf(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
  const server = await serve(body);
  const folder = await mkdtemp(join(tmpdir(), "jarvis-ort-"));
  try {
    const release = testRelease(server, body);
    const cached = join(folder, release.files[0].name);
    await writeFile(cached, "someone else's");
    await fetchFiles(folder, release);
    assert.equal(await readFile(cached, "utf8"), CONTENTS[release.files[0].name]);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});
