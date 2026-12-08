// Downloads Microsoft's ONNX Runtime DLL the wake word loads at run time
// (JAR-178), checked by SHA-256 before the Tauri bundle ships it.
//
// Usage: node .github/scripts/onnxruntime.mjs <folder>
//
// Writes <folder>/onnxruntime.dll. Prints JARVIS_ORT_DLL=<path>; in GitHub
// Actions (GITHUB_ENV set), also adds it to the environment of the next
// steps. A DLL already in <folder> with the right digest is kept.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream, existsSync } from "node:fs";
import { appendFile, mkdir, rename, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { pathToFileURL } from "node:url";

/**
 * Microsoft's release of ONNX Runtime the app ships (JAR-178): 1.31.0, the
 * first the wake word's models run on. The archive is checked by its
 * publish digest; the DLL inside is checked too, measured from that archive.
 */
export const RELEASE = {
  version: "1.31.0",
  name: "onnxruntime-win-x64-1.31.0",
  url: "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/onnxruntime-win-x64-1.31.0.zip",
  sha256: "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
  dll: "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll",
  dllSha256: "0c42dc4e278f0968fdf9ebf1b1e54a74c657a9942e70803e453c91993451cf4c",
};

async function sha256File(path) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(path), hash);
  return hash.digest("hex");
}

/**
 * Downloads `url` to `path`, through a temporary file renamed only once its
 * digest is right.
 */
async function download(url, path, sha256) {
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

/** Extracts `archive` (a zip) into `folder`. */
function extract(archive, folder) {
  // Windows 10 and later ship bsdtar, which reads zip; the `tar` that Git
  // puts first in the PATH of a runner may not.
  const tar =
    process.platform === "win32"
      ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe")
      : "unzip";
  const args = process.platform === "win32" ? ["-xf", archive, "-C", folder] : ["-q", "-o", archive, "-d", folder];
  const result = spawnSync(tar, args, { stdio: "inherit" });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`${tar} failed with status ${result.status}`);
  }
}

/**
 * The DLL of `release` in `folder`, downloaded and checked when it is not
 * there.
 */
export async function fetchDll(folder, release = RELEASE) {
  const target = join(folder, "onnxruntime.dll");
  if (existsSync(target) && (await sha256File(target)) === release.dllSha256) {
    return target;
  }
  const archive = join(folder, `${release.name}.zip`);
  await download(release.url, archive, release.sha256);
  const extracted = join(folder, `${release.name}-extract`);
  await rm(extracted, { recursive: true, force: true });
  await mkdir(extracted, { recursive: true });
  try {
    extract(archive, extracted);
    const dll = join(extracted, ...release.dll.split("/"));
    const digest = await sha256File(dll);
    if (digest !== release.dllSha256) {
      throw new Error(`${dll}: SHA-256 ${digest}, expected ${release.dllSha256}`);
    }
    await rm(target, { force: true });
    await rename(dll, target);
  } finally {
    await rm(archive, { force: true });
    await rm(extracted, { recursive: true, force: true });
  }
  return target;
}

async function main() {
  const [folderArgument] = process.argv.slice(2);
  if (!folderArgument) {
    throw new Error("usage: node .github/scripts/onnxruntime.mjs <folder>");
  }
  const folder = resolve(folderArgument);
  await mkdir(folder, { recursive: true });
  const dll = await fetchDll(folder);
  const line = `JARVIS_ORT_DLL=${dll}`;
  console.log(line);
  if (process.env.GITHUB_ENV) {
    await appendFile(process.env.GITHUB_ENV, `${line}\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
