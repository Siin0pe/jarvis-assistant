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
import { missingFiles } from "./onnxruntime/plan.mjs";
import { RELEASE } from "./onnxruntime/release.mjs";

export { RELEASE };

/**
 * The files of `release` in `folder`, downloaded and checked when one is not
 * there with the right digest. Returns their paths, by name.
 */
export async function fetchFiles(folder, release = RELEASE) {
  const paths = new Map();
  const digests = new Map();
  for (const file of release.files) {
    const path = join(folder, file.name);
    paths.set(file.name, path);
    if (existsSync(path)) {
      digests.set(file.name, await sha256File(path));
    }
  }
  const missing = missingFiles(release.files, digests);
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
