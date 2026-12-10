// Downloads the sherpa-onnx static libraries and the models of the voice tests
// (JAR-81), each checked by SHA-256 before use. CI builds with
// `SHERPA_ONNX_LIB_DIR` set to the libraries it extracts: why, in ADR-0025.
//
// Usage: node .github/scripts/sherpa-onnx.mjs <folder>
//
// Prints the variables to set for cargo and the tests; in GitHub Actions
// (`GITHUB_ENV` set), also adds them to the environment of the next steps.
// Files already in <folder> with the right digest are kept: a run restored from
// the cache downloads nothing.

import { existsSync } from "node:fs";
import { appendFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { download, extractTarBz2, sha256File } from "./download.mjs";
import { TEST_ARCHIVES, TEST_FILES, archiveFor } from "./sherpa-onnx/release.mjs";

export { TEST_ARCHIVES, TEST_FILES, VERSION, archiveFor } from "./sherpa-onnx/release.mjs";

/** Keeps `path` when its digest is right, downloads it otherwise. */
async function fetchFile(url, path, sha256) {
  if (existsSync(path) && (await sha256File(path)) === sha256) {
    return;
  }
  await download(url, path, sha256);
}

/**
 * Extracts `archive`, whose top folder is `archive.name`, in `folder` unless
 * a complete extraction of the same archive is there, and returns its folder.
 */
async function fetchArchive(folder, archive) {
  const top = join(folder, archive.name);
  // Written last: its presence means the extraction finished.
  const marker = join(top, ".sha256");
  if (existsSync(marker) && (await readFile(marker, "utf8")) === archive.sha256) {
    return top;
  }
  await rm(join(folder, archive.name), { recursive: true, force: true });
  const path = join(folder, `${archive.name}.tar.bz2`);
  await download(archive.url, path, archive.sha256);
  try {
    extractTarBz2(path, folder);
  } finally {
    // The archive is not needed once extracted, and the cache would keep it.
    await rm(path, { force: true });
  }
  await writeFile(marker, archive.sha256);
  return top;
}

async function main() {
  const [folderArgument] = process.argv.slice(2);
  if (!folderArgument) {
    throw new Error("usage: node .github/scripts/sherpa-onnx.mjs <folder>");
  }
  const folder = resolve(folderArgument);
  await mkdir(folder, { recursive: true });
  const libraries = await fetchArchive(folder, archiveFor(process.platform, process.arch));
  const variables = { SHERPA_ONNX_LIB_DIR: join(libraries, "lib") };
  for (const archive of TEST_ARCHIVES) {
    variables[archive.variable] = await fetchArchive(folder, archive);
  }
  for (const file of TEST_FILES) {
    const path = join(folder, file.name);
    await fetchFile(file.url, path, file.sha256);
    variables[file.variable] = path;
  }

  const lines = Object.entries(variables).map(([name, value]) => `${name}=${value}`);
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
