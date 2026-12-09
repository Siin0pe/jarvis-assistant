import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { crc32 } from "node:zlib";

import { RELEASE, TRIPLE, fetchFiles, stage, withSidecar } from "./llama-server.mjs";

/**
 * A zip archive of `entries` (name, content), stored without compression: a
 * reference archive for the extraction, built here so no test downloads
 * Microsoft's 83 MB one.
 */
function zipOf(entries) {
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

/** Serves each archive of `bodies` at its own path, and counts the requests. */
async function serve(bodies) {
  let hits = 0;
  const server = createServer((request, response) => {
    hits += 1;
    const body = bodies[request.url];
    if (body === undefined) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-length": body.length });
    response.end(body);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address();
  return {
    base: `http://127.0.0.1:${port}`,
    hits: () => hits,
    close: () => new Promise((resolve, reject) => server.close((error) => (error ? reject(error) : resolve()))),
  };
}

const sha256 = (content) => createHash("sha256").update(content).digest("hex");

/** A release of two small archives, served by `server`, with the real file names. */
function testRelease(server, archives) {
  return {
    ...RELEASE,
    archives: RELEASE.archives.map((archive, index) => ({
      ...archive,
      url: `${server.base}/${index}.zip`,
      sha256: sha256(archives[index]),
    })),
  };
}

/** The archives as the real ones hold their files: each entry's content is its name. */
function fakeArchives() {
  return RELEASE.archives.map((archive) => zipOf(archive.entries.map((name) => [name, `content of ${name}`])));
}

test("the llama.cpp release is one pinned tag, CUDA 13.5, checked by SHA-256", () => {
  assert.equal(RELEASE.tag, "b13098");
  assert.equal(RELEASE.cuda, "13.5");
  // Blackwell (sm_120, the RTX 5080) has native code only in CUDA 12.8 and
  // later: llama.cpp's release builds list `120a-real` from that version.
  assert.ok(Number(RELEASE.cuda) >= 12.8, "the build must hold sm_120 code");
  assert.equal(RELEASE.archives.length, 2);
  for (const archive of RELEASE.archives) {
    assert.match(archive.sha256, /^[0-9a-f]{64}$/);
    assert.ok(archive.url.startsWith(`https://github.com/ggml-org/llama.cpp/releases/download/${RELEASE.tag}/`));
    assert.ok(archive.url.endsWith(archive.name));
    assert.ok(archive.name.includes("win-cuda-13.5-x64"), archive.name);
  }
  const [llama, cudart] = RELEASE.archives;
  assert.ok(llama.entries.includes("llama-server.exe"));
  assert.ok(llama.entries.includes("ggml-cuda.dll"));
  assert.ok(llama.entries.includes("llama-server-impl.dll"));
  // The three redistributable files of NVIDIA's Attachment A, and no other.
  assert.deepEqual([...cudart.entries].sort(), ["cublas64_13.dll", "cublasLt64_13.dll", "cudart64_13.dll"]);
  // Nothing else of the archive is shipped: no other tool of llama.cpp.
  for (const name of llama.entries) {
    assert.ok(name === "llama-server.exe" || !name.endsWith(".exe"), name);
    assert.ok(!/bench|quantize|perplexity|imatrix|cli|tokenize/.test(name), name);
  }
});

test("the repository holds the notice the installer ships", async () => {
  const notice = await readFile(new URL(`../../crates/jarvis-shell/src-tauri/${RELEASE.notice}`, import.meta.url), "utf8");
  assert.ok(notice.includes("MIT License"));
  assert.ok(notice.includes("Copyright (c) 2023-2026 The ggml authors"));
  assert.ok(notice.includes("Attachment A"));
  assert.ok(notice.includes("cublasLt64_13.dll"));
  assert.ok(notice.includes("580"));
});

test("tauri.conf.json names no sidecar: only the release adds it", async () => {
  for (const file of ["tauri.conf.json", "tauri.windows.conf.json", "tauri.macos.conf.json"]) {
    const config = JSON.parse(await readFile(new URL(`../../crates/jarvis-shell/src-tauri/${file}`, import.meta.url), "utf8"));
    assert.equal(config.bundle?.externalBin, undefined, file);
    for (const key of Object.keys(config.bundle?.resources ?? {})) {
      assert.ok(!key.includes("llama-server"), `${file}: ${key}`);
    }
  }
});

test("the files are downloaded, checked and extracted, and the archives deleted", async () => {
  const archives = fakeArchives();
  const server = await serve({ "/0.zip": archives[0], "/1.zip": archives[1] });
  const folder = await mkdtemp(join(tmpdir(), "llama-server-"));
  try {
    const release = testRelease(server, archives);
    const { target, names } = await fetchFiles(folder, release);
    assert.equal(names.length, RELEASE.archives.flatMap((archive) => archive.entries).length);
    for (const name of names) {
      assert.equal(await readFile(join(target, name), "utf8"), `content of ${name}`);
    }
    assert.deepEqual((await readdir(folder)).sort(), ["files"]);
    // A second run finds everything: no request.
    const hits = server.hits();
    await fetchFiles(folder, release);
    assert.equal(server.hits(), hits);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("an archive whose digest is not the pinned one is refused", async () => {
  const archives = fakeArchives();
  const server = await serve({ "/0.zip": archives[0], "/1.zip": archives[1] });
  const folder = await mkdtemp(join(tmpdir(), "llama-server-"));
  try {
    const release = testRelease(server, archives);
    release.archives[0] = { ...release.archives[0], sha256: "0".repeat(64) };
    await assert.rejects(fetchFiles(folder, release), /SHA-256/);
    assert.equal(existsSync(join(folder, "files", "llama-server.exe")), false);
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("an archive that lacks a file the application needs is refused", async () => {
  const archives = fakeArchives();
  // The second archive misses its first file.
  archives[1] = zipOf(RELEASE.archives[1].entries.slice(1).map((name) => [name, "x"]));
  const server = await serve({ "/0.zip": archives[0], "/1.zip": archives[1] });
  const folder = await mkdtemp(join(tmpdir(), "llama-server-"));
  try {
    await assert.rejects(fetchFiles(folder, testRelease(server, archives)));
  } finally {
    await server.close();
    await rm(folder, { recursive: true, force: true });
  }
});

test("the launcher becomes the sidecar and the rest the bundle's resources", async () => {
  const folder = await mkdtemp(join(tmpdir(), "llama-server-"));
  try {
    const target = join(folder, "files");
    await mkdir(target, { recursive: true });
    const names = RELEASE.archives.flatMap((archive) => archive.entries);
    for (const name of names) {
      await writeFile(join(target, name), name);
    }
    const tauri = join(folder, "src-tauri");
    await mkdir(join(tauri, "notices"), { recursive: true });
    await writeFile(join(tauri, RELEASE.notice), "notice");
    const bundle = await stage({ target, names }, tauri);

    assert.deepEqual(bundle.externalBin, ["binaries/llama-server"]);
    assert.equal(await readFile(join(tauri, "binaries", `llama-server-${TRIPLE}.exe`), "utf8"), "llama-server.exe");
    // Next to the executable, where Windows looks for a DLL: flat names.
    for (const [source, destination] of Object.entries(bundle.resources)) {
      assert.ok(!destination.includes("/"), destination);
      assert.ok(existsSync(join(tauri, source)), source);
    }
    const destinations = Object.values(bundle.resources);
    for (const dll of ["ggml-cuda.dll", "llama-server-impl.dll", "cudart64_13.dll", "cublas64_13.dll", "cublasLt64_13.dll"]) {
      assert.ok(destinations.includes(dll), dll);
    }
    assert.ok(destinations.includes(RELEASE.licenseName));
    assert.ok(destinations.includes(RELEASE.noticeName));
    assert.ok(!destinations.includes("llama-server.exe"));
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
});

test("the notice must exist before the bundle is staged", async () => {
  const folder = await mkdtemp(join(tmpdir(), "llama-server-"));
  try {
    const target = join(folder, "files");
    await mkdir(target, { recursive: true });
    const names = RELEASE.archives.flatMap((archive) => archive.entries);
    for (const name of names) {
      await writeFile(join(target, name), name);
    }
    await assert.rejects(stage({ target, names }, join(folder, "src-tauri")), /notice/);
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
});

test("the release's configuration keeps what it had and gains the sidecar", () => {
  const bundle = { externalBin: ["binaries/llama-server"], resources: { "resources/llama-server/a.dll": "a.dll" } };
  const config = {
    bundle: { targets: ["nsis"], createUpdaterArtifacts: true, resources: { "resources/onnxruntime.dll": "onnxruntime.dll" } },
    plugins: { updater: { pubkey: "key" } },
  };
  assert.deepEqual(withSidecar(config, bundle), {
    bundle: {
      targets: ["nsis"],
      createUpdaterArtifacts: true,
      externalBin: ["binaries/llama-server"],
      resources: { "resources/onnxruntime.dll": "onnxruntime.dll", "resources/llama-server/a.dll": "a.dll" },
    },
    plugins: { updater: { pubkey: "key" } },
  });
});
