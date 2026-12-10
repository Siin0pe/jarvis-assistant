import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, win32 } from "node:path";
import test from "node:test";

import { archiveTool, download, sha256File } from "./download.mjs";

const sha256 = (content) => createHash("sha256").update(content).digest("hex");

/** Serves `body` on every request and counts them. */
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
    url: `http://127.0.0.1:${port}/release.zip`,
    hits: () => hits,
    close: () => new Promise((resolve, reject) => server.close((error) => (error ? reject(error) : resolve()))),
  };
}

test("the archive tool follows the system, and Windows needs SystemRoot", () => {
  assert.equal(archiveTool("unzip", "linux", {}), "unzip");
  assert.equal(archiveTool("unzip", "darwin", {}), "unzip");
  assert.equal(
    archiveTool("unzip", "win32", { SystemRoot: "D:\\Windows" }),
    win32.join("D:\\Windows", "System32", "tar.exe"),
  );
  assert.throws(() => archiveTool("tar", "win32", {}), /SystemRoot is not set/);
});

test("hashes a file by blocks", async () => {
  const folder = await mkdtemp(join(tmpdir(), "jarvis-download-"));
  try {
    const path = join(folder, "file.bin");
    await writeFile(path, "the bytes");
    assert.equal(await sha256File(path), sha256("the bytes"));
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
});

test("downloads a file whose digest is the expected one, and leaves no part", async () => {
  const body = Buffer.from("release bytes");
  const server = await serve(body);
  const folder = await mkdtemp(join(tmpdir(), "jarvis-download-"));
  try {
    const path = join(folder, "release.zip");
    await download(server.url, path, sha256(body));
    assert.equal(await readFile(path, "utf8"), "release bytes");
    // The temporary file was renamed, not kept beside the target.
    assert.deepEqual(await readdir(folder), ["release.zip"]);
    assert.equal(server.hits(), 1);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("refuses bytes whose digest is not the expected one, and keeps no file", async () => {
  const body = Buffer.from("someone else's bytes");
  const server = await serve(body);
  const folder = await mkdtemp(join(tmpdir(), "jarvis-download-"));
  try {
    const path = join(folder, "release.zip");
    await assert.rejects(download(server.url, path, "0".repeat(64)), /SHA-256 .*, expected 0{64}/);
    assert.deepEqual(await readdir(folder), []);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});
