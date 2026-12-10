// Downloads Microsoft's ONNX Runtime DLL the wake word loads at run time
// (JAR-178) with the license and third-party notices the MIT license requires
// the bundle to carry (JAR-219), each checked by SHA-256.
//
// Usage: node .github/scripts/onnxruntime.mjs <folder>
//
// Writes the files below in <folder>. Prints JARVIS_ORT_DLL=<path> and the
// path of each notice file; in GitHub Actions (GITHUB_ENV set), also adds
// them to the environment of the next steps. Files already in <folder> with
// the right digest are kept.

import { existsSync } from "node:fs";
import { appendFile, mkdir, rename, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { download, extractZip, sha256File } from "./download.mjs";

/**
 * Microsoft's release of ONNX Runtime the app ships (JAR-178): 1.31.0, the
 * first the wake word's models run on. The archive is checked by its
 * publish digest; each file inside is checked too, measured from that archive.
 *
 * `files` are the files the Windows bundle ships and copies into
 * `crates/jarvis-shell/src-tauri/resources/` (JAR-219): the DLL, and the
 * license and third-party notices the MIT license requires with a copy.
 */
export const RELEASE = {
  version: "1.31.0",
  name: "onnxruntime-win-x64-1.31.0",
  url: "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/onnxruntime-win-x64-1.31.0.zip",
  sha256: "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
  files: [
    {
      variable: "JARVIS_ORT_DLL",
      name: "onnxruntime.dll",
      entry: "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll",
      sha256: "0c42dc4e278f0968fdf9ebf1b1e54a74c657a9942e70803e453c91993451cf4c",
    },
    {
      variable: "JARVIS_ORT_LICENSE",
      name: "onnxruntime-LICENSE",
      entry: "onnxruntime-win-x64-1.31.0/LICENSE",
      sha256: "c250d6278f0b47a6439fb7592b08b58a55eb9f535aa49a1db63211c3f982b674",
    },
    {
      variable: "JARVIS_ORT_NOTICES",
      name: "onnxruntime-ThirdPartyNotices.txt",
      entry: "onnxruntime-win-x64-1.31.0/ThirdPartyNotices.txt",
      sha256: "c53a76501ef60db6f865f20599f220761201ac4057683acefdab37d861b86622",
    },
  ],
};

/**
 * The files of `release` in `folder`, downloaded and checked when one is not
 * there with the right digest. Returns their paths, by name.
 */
export async function fetchFiles(folder, release = RELEASE) {
  const paths = new Map();
  const missing = [];
  for (const file of release.files) {
    const path = join(folder, file.name);
    if (existsSync(path) && (await sha256File(path)) === file.sha256) {
      paths.set(file.name, path);
    } else {
      missing.push(file);
    }
  }
  if (missing.length === 0) {
    return paths;
  }

  const archive = join(folder, `${release.name}.zip`);
  await download(release.url, archive, release.sha256);
  const extracted = join(folder, `${release.name}-extract`);
  await rm(extracted, { recursive: true, force: true });
  await mkdir(extracted, { recursive: true });
  try {
    // Only what the bundle ships: the archive also holds a 429 MB debug
    // database.
    extractZip(archive, extracted, missing.map((file) => file.entry));
    for (const file of missing) {
      const source = join(extracted, ...file.entry.split("/"));
      const digest = await sha256File(source);
      if (digest !== file.sha256) {
        throw new Error(`${source}: SHA-256 ${digest}, expected ${file.sha256}`);
      }
      const target = join(folder, file.name);
      await rm(target, { force: true });
      await rename(source, target);
      paths.set(file.name, target);
    }
  } finally {
    await rm(archive, { force: true });
    await rm(extracted, { recursive: true, force: true });
  }
  return paths;
}

async function main() {
  const [folderArgument] = process.argv.slice(2);
  if (!folderArgument) {
    throw new Error("usage: node .github/scripts/onnxruntime.mjs <folder>");
  }
  const folder = resolve(folderArgument);
  await mkdir(folder, { recursive: true });
  const paths = await fetchFiles(folder);
  const lines = RELEASE.files.map((file) => `${file.variable}=${paths.get(file.name)}`);
  console.log(lines.join("\n"));
  if (process.env.GITHUB_ENV) {
    await appendFile(process.env.GITHUB_ENV, `${lines.join("\n")}\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
