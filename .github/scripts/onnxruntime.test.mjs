import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { crc32 } from "node:zlib";

import { RELEASE, fetchFiles } from "./onnxruntime.mjs";

/**
 * A zip archive of `entries` (name, content), stored without compression: a
 * reference archive for the extraction, built here so no test downloads
 * Microsoft's 83 MB one.
 */
function archive(entries) {
  const parts = [];
  const directory = [];
  let offset = 0;
  for (const [name, content] of entries) {
    const data = Buffer.from(content);
    const nameBytes = Buffer.from(name);
    const crc = crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6);
    local.writeUInt16LE(0, 8);
    local.writeUInt16LE(0, 10);
    local.writeUInt16LE(0, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(data.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBytes.length, 26);
    local.writeUInt16LE(0, 28);
    parts.push(local, nameBytes, data);
    const header = Buffer.alloc(46);
    header.writeUInt32LE(0x02014b50, 0);
    header.writeUInt16LE(20, 4);
    header.writeUInt16LE(20, 6);
    header.writeUInt16LE(0x0800, 8);
    header.writeUInt16LE(0, 10);
    header.writeUInt16LE(0, 12);
    header.writeUInt16LE(0, 14);
    header.writeUInt32LE(crc, 16);
    header.writeUInt32LE(data.length, 20);
    header.writeUInt32LE(data.length, 24);
    header.writeUInt16LE(nameBytes.length, 28);
    header.writeUInt16LE(0, 30);
    header.writeUInt16LE(0, 32);
    header.writeUInt16LE(0, 34);
    header.writeUInt16LE(0, 36);
    header.writeUInt32LE(0, 38);
    header.writeUInt32LE(offset, 42);
    directory.push(header, nameBytes);
    offset += local.length + nameBytes.length + data.length;
  }
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(Buffer.concat(directory).length, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);
  return Buffer.concat([...parts, ...directory, end]);
}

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

test("the ONNX Runtime release is Microsoft's 1.31.0, checked by SHA-256", () => {
  assert.equal(
    RELEASE.url,
    "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/onnxruntime-win-x64-1.31.0.zip",
  );
  assert.match(RELEASE.sha256, /^[0-9a-f]{64}$/);
  const entries = RELEASE.files.map((file) => file.entry);
  assert.deepEqual(entries, [
    "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll",
    "onnxruntime-win-x64-1.31.0/LICENSE",
    "onnxruntime-win-x64-1.31.0/ThirdPartyNotices.txt",
  ]);
  for (const file of RELEASE.files) {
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
  const body = archive(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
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

test("refuses a file whose digest is not the archive's", async () => {
  const body = archive(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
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
  const body = archive(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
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
  const body = archive(RELEASE.files.map((file) => [file.entry, CONTENTS[file.name]]));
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
