// Downloads and archives shared by the CI scripts that fetch a release:
// `llama-server.mjs`, `onnxruntime.mjs` and `sherpa-onnx.mjs`.
//
// A leaf: it imports no sibling. `download` writes to a temporary file beside
// the target and renames it only once the SHA-256 matches, so a cut download
// never looks finished; `extractZip` and `extractTarBz2` use the system's own
// tool, and on Windows `%SystemRoot%\System32\tar.exe` (bsdtar, which reads
// both formats) rather than the `tar` Git may put first in a runner's PATH.
//
// The three callers carried a copy of all of this until JAR-288
// (AGENTS.md, « Module layout »: a helper used by several files lives once).

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream } from "node:fs";
import { rename, rm } from "node:fs/promises";
import { win32 } from "node:path";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";

/**
 * The SHA-256 of a file, read by blocks.
 *
 * @param {string} path File to hash.
 * @returns {Promise<string>} Its digest, lowercase hexadecimal.
 */
export async function sha256File(path) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(path), hash);
  return hash.digest("hex");
}

/**
 * Downloads `url` to `path`, through a temporary file renamed only once its
 * digest is right.
 *
 * @param {string} url Address to download.
 * @param {string} path Destination file.
 * @param {string} sha256 The digest `url` must have.
 * @throws {Error} When the request fails or the bytes have another digest.
 */
export async function download(url, path, sha256) {
  const response = await fetch(url);
  if (!response.ok || !response.body) {
    throw new Error(`${url}: HTTP ${response.status}`);
  }
  const partial = `${path}.${process.pid}.part`;
  const hash = createHash("sha256");
  const hashing = new Transform({
    transform(chunk, _encoding, callback) {
      hash.update(chunk);
      callback(null, chunk);
    },
  });
  try {
    await pipeline(Readable.fromWeb(response.body), hashing, createWriteStream(partial));
    const digest = hash.digest("hex");
    if (digest !== sha256) {
      throw new Error(`${url}: SHA-256 ${digest}, expected ${sha256}`);
    }
    await rename(partial, path);
  } finally {
    await rm(partial, { force: true });
  }
}

/**
 * The tool that opens an archive: `unzip` or `tar` elsewhere, and Windows'
 * own `tar.exe`, which reads zip and bzip2.
 *
 * Pure in `platform` and `env` so the Windows rule is tested on every system.
 *
 * @param {string} name The tool's name outside Windows (`unzip`, `tar`).
 * @param {string} platform `process.platform`, unless a test passes another.
 * @param {object} env `process.env`, unless a test passes another.
 * @returns {string} The program to run.
 * @throws {Error} On Windows without `SystemRoot`, rather than guessing `C:\Windows`.
 */
export function archiveTool(name, platform = process.platform, env = process.env) {
  if (platform !== "win32") {
    return name;
  }
  const systemRoot = env.SystemRoot;
  if (!systemRoot) {
    throw new Error(`SystemRoot is not set: cannot find Windows' ${name}.exe`);
  }
  return win32.join(systemRoot, "System32", "tar.exe");
}

/** Runs `program` and returns once it succeeded. */
function run(program, args) {
  const result = spawnSync(program, args, { stdio: "inherit" });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`${program} failed with status ${result.status}`);
  }
}

/**
 * Extracts the `entries` of `archive` (a zip) into `folder`.
 *
 * @param {string} archive The zip file.
 * @param {string} folder Destination folder.
 * @param {string[]} entries The archive's members to extract, by name.
 */
export function extractZip(archive, folder, entries) {
  const tool = archiveTool("unzip");
  const args =
    process.platform === "win32"
      ? ["-xf", archive, "-C", folder, ...entries]
      : ["-q", "-o", archive, "-d", folder, ...entries];
  run(tool, args);
}

/**
 * Extracts `archive` (a tar.bz2) into `folder`.
 *
 * @param {string} archive The tar.bz2 file.
 * @param {string} folder Destination folder.
 */
export function extractTarBz2(archive, folder) {
  run(archiveTool("tar"), ["-xjf", archive, "-C", folder]);
}
