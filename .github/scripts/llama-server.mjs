// Downloads the CUDA build of llama-server and the CUDA runtime it needs, and
// stages them for the Windows installer (JAR-252, ADR-0070).
//
// Usage: node .github/scripts/llama-server.mjs <download-folder> <src-tauri-folder> [config-file]
//
// Each archive is checked by the SHA-256 its release publishes, which was
// also measured on the downloaded file when the pin was chosen. Then:
//   <src-tauri-folder>/binaries/llama-server-x86_64-pc-windows-msvc.exe  the sidecar (`externalBin`)
//   <src-tauri-folder>/resources/llama-server/*                          its DLLs and the OpenMP license
// and, when `config-file` is given (the release's `--config` file), its
// `bundle.externalBin` and `bundle.resources` are added so Tauri puts the
// DLLs next to the executable, where Windows finds them. `tauri.conf.json`
// itself never names the sidecar: the CI builds of a pull request have none.

import { existsSync } from "node:fs";
import { copyFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { download, extractZip } from "./download.mjs";
import { archivesToFetch, stagingPlan } from "./llama-server/plan.mjs";
import { RELEASE, TRIPLE } from "./llama-server/release.mjs";

export { RELEASE, TRIPLE };

/**
 * The files of `release` in `folder/files`, downloaded, checked and extracted
 * from each archive whose files are not all there already. Returns their names.
 * The archives are deleted: they hold 770 MB the job does not need again.
 */
export async function fetchFiles(folder, release = RELEASE) {
  const target = join(folder, "files");
  await mkdir(target, { recursive: true });
  const names = release.archives.flatMap((archive) => archive.entries);
  const present = new Set(names.filter((name) => existsSync(join(target, name))));
  for (const archive of archivesToFetch(release.archives, present)) {
    const zip = join(folder, archive.name);
    await download(archive.url, zip, archive.sha256);
    try {
      extractZip(zip, target, archive.entries);
    } finally {
      await rm(zip, { force: true });
    }
    for (const name of archive.entries) {
      if (!existsSync(join(target, name))) {
        throw new Error(`${archive.name} has no ${name}`);
      }
    }
  }
  return { target, names };
}

/**
 * Puts the files where Tauri reads them: the launcher as the sidecar, the
 * rest as resources, and the repository's notice. Returns the `bundle` part
 * of the configuration that names them.
 */
export async function stage({ target, names }, tauriFolder, release = RELEASE) {
  const plan = stagingPlan(names, release);
  const binaries = join(tauriFolder, "binaries");
  const resources = join(tauriFolder, "resources", "llama-server");
  await mkdir(binaries, { recursive: true });
  await mkdir(resources, { recursive: true });
  await copyFile(join(target, "llama-server.exe"), join(binaries, `llama-server-${TRIPLE}.exe`));
  for (const { source, destination } of plan.copies) {
    await copyFile(join(target, source), join(resources, destination));
  }
  if (!existsSync(join(tauriFolder, release.notice))) {
    throw new Error(`${release.notice} is missing: the bundle must carry the notices`);
  }
  return { externalBin: plan.externalBin, resources: plan.resources };
}

/** `config` (the release's `--config` object) with the sidecar and its files added. */
export function withSidecar(config, bundle) {
  return {
    ...config,
    bundle: {
      ...config.bundle,
      externalBin: bundle.externalBin,
      resources: { ...config.bundle?.resources, ...bundle.resources },
    },
  };
}

async function main() {
  const [downloadArgument, tauriArgument, configFile] = process.argv.slice(2);
  if (!downloadArgument || !tauriArgument) {
    throw new Error(
      "usage: node .github/scripts/llama-server.mjs <download-folder> <src-tauri-folder> [config-file]",
    );
  }
  const folder = resolve(downloadArgument);
  await mkdir(folder, { recursive: true });
  const bundle = await stage(await fetchFiles(folder), resolve(tauriArgument));
  if (configFile) {
    const config = JSON.parse(await readFile(configFile, "utf8"));
    await writeFile(configFile, JSON.stringify(withSidecar(config, bundle)));
  }
  console.log(`llama-server ${RELEASE.tag} (CUDA ${RELEASE.cuda}): ${Object.keys(bundle.resources).length} files staged`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
