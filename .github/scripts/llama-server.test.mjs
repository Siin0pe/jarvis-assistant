import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { RELEASE, TRIPLE, fetchFiles, stage, withSidecar } from "./llama-server.mjs";
import { archivesToFetch, stagingPlan } from "./llama-server/plan.mjs";
import { zipOf } from "./support/zip.mjs";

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

/** A release of small archives, served by `server`, with the real file names. */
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

test("the llama.cpp release is one pinned tag, a CUDA with sm_120 code, checked by SHA-256", () => {
  // Blackwell (sm_120) has native code only in CUDA 12.8 and later:
  // llama.cpp's release builds list `120a-real` from that version.
  assert.ok(Number(RELEASE.cuda) >= 12.8, "the build must hold sm_120 code");
  for (const archive of RELEASE.archives) {
    assert.match(archive.sha256, /^[0-9a-f]{64}$/);
    assert.ok(archive.url.startsWith(`https://github.com/ggml-org/llama.cpp/releases/download/${RELEASE.tag}/`));
    assert.ok(archive.url.endsWith(archive.name));
    if (archive === RELEASE.archives[2]) {
      assert.equal(archive.name, `llama-${RELEASE.tag}-bin-win-vulkan-x64.zip`);
    } else {
      assert.ok(archive.name.includes(`win-cuda-${RELEASE.cuda}-x64`), archive.name);
    }
  }
  const [llama, cudart, vulkan] = RELEASE.archives;
  assert.deepEqual(vulkan.entries, ["ggml-vulkan.dll"]);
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
  // Every redistributable NVIDIA file the installer ships is named in it.
  const [, cudart] = RELEASE.archives;
  for (const name of cudart.entries) assert.ok(notice.includes(name), name);
});

test("tauri.conf.json names no sidecar: only the release adds it", async () => {
  for (const file of ["tauri.conf.json", "tauri.macos.conf.json"]) {
    const config = JSON.parse(await readFile(new URL(`../../crates/jarvis-shell/src-tauri/${file}`, import.meta.url), "utf8"));
    assert.equal(config.bundle?.externalBin, undefined, file);
    for (const key of Object.keys(config.bundle?.resources ?? {})) {
      assert.ok(!key.includes("llama-server"), `${file}: ${key}`);
    }
  }
});

test("the files are downloaded, checked and extracted, and the archives deleted", async () => {
  const archives = fakeArchives();
  const server = await serve({ "/0.zip": archives[0], "/1.zip": archives[1], "/2.zip": archives[2] });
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
  const server = await serve({ "/0.zip": archives[0], "/1.zip": archives[1], "/2.zip": archives[2] });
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
  const server = await serve({ "/0.zip": archives[0], "/1.zip": archives[1], "/2.zip": archives[2] });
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
    bundle: { targets: ["nsis"], createUpdaterArtifacts: true, resources: { "resources/NOTICE.txt": "NOTICE.txt" } },
    plugins: { updater: { pubkey: "key" } },
  };
  assert.deepEqual(withSidecar(config, bundle), {
    bundle: {
      targets: ["nsis"],
      createUpdaterArtifacts: true,
      externalBin: ["binaries/llama-server"],
      resources: { "resources/NOTICE.txt": "NOTICE.txt", "resources/llama-server/a.dll": "a.dll" },
    },
    plugins: { updater: { pubkey: "key" } },
  });
});

test("only an archive with a missing file is downloaded", () => {
  const archives = [{ entries: ["a", "b"] }, { entries: ["c"] }];
  assert.deepEqual(
    archivesToFetch(archives, new Set(["a", "b"])).map((archive) => archive.entries[0]),
    ["c"],
  );
  assert.deepEqual(
    archivesToFetch(archives, new Set(["a"])).map((archive) => archive.entries[0]),
    ["a", "c"],
  );
  assert.deepEqual(archivesToFetch([], new Set()), []);
});

test("the staging plan renames the license, skips the launcher and names the notice", () => {
  const plan = stagingPlan(["llama-server.exe", "ggml.dll", "LICENSE-LLVM-OpenMP"], RELEASE);
  assert.deepEqual(plan.externalBin, ["binaries/llama-server"]);
  assert.deepEqual(plan.copies, [
    { source: "ggml.dll", destination: "ggml.dll" },
    { source: "LICENSE-LLVM-OpenMP", destination: RELEASE.licenseName },
  ]);
  assert.equal(plan.resources[`resources/llama-server/${RELEASE.licenseName}`], RELEASE.licenseName);
  assert.equal(plan.resources[RELEASE.notice], RELEASE.noticeName);
  assert.equal(plan.resources["resources/llama-server/llama-server.exe"], undefined);
});
