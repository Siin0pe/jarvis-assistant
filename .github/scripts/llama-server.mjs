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

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream, existsSync } from "node:fs";
import { copyFile, mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { pathToFileURL } from "node:url";

/** The Rust target the sidecar is named for (`llama-server-<triple>.exe`). */
export const TRIPLE = "x86_64-pc-windows-msvc";

/**
 * llama.cpp build b13098 (2026-12-09), CUDA 13.5, and the cudart bundle its
 * releases publish for it. CUDA 13.5 rather than 12.4 for Blackwell (the RTX
 * 5080 of the first beta, sm_120): the release workflow's default architecture
 * list holds `120a-real` only from CUDA 12.8 on, and the 12.4 build stops at
 * `90-virtual`, a PTX the driver would have to compile for the card at its
 * first start (`ggml/src/ggml-cuda/CMakeLists.txt` at b13098; ADR-0070). A
 * CUDA 13.x application runs on a Windows NVIDIA driver 580 or later (NVIDIA's
 * CUDA Toolkit release notes, table 2: CUDA 13.0 is the R580 branch, and
 * "existing CUDA 13.x applications run on drivers >=580"); `jarvis-model` says so
 * when llama-server cannot start for lack of it. The cudart archive has no
 * version in its name: the digest is what pins it.
 */
export const RELEASE = {
  tag: "b13098",
  cuda: "13.5",
  archives: [
    {
      name: "llama-b13098-bin-win-cuda-13.5-x64.zip",
      url: "https://github.com/ggml-org/llama.cpp/releases/download/b13098/llama-b13098-bin-win-cuda-13.5-x64.zip",
      sha256: "520e94044caa2fcd6c90c962c9bd0053dd2d32b617115e20254cedb43d184105",
      // What the application needs of the archive: the server's launcher and
      // its library, the ggml backends (CUDA, and the CPU ones it falls back
      // on), and the OpenMP runtime and its license. Not the other tools.
      entries: [
        "llama-server.exe",
        "llama-server-impl.dll",
        "llama-common.dll",
        "llama.dll",
        "mtmd.dll",
        "ggml.dll",
        "ggml-base.dll",
        "ggml-cuda.dll",
        "ggml-rpc.dll",
        "libomp.dll",
        "ggml-cpu-alderlake.dll",
        "ggml-cpu-cannonlake.dll",
        "ggml-cpu-cascadelake.dll",
        "ggml-cpu-cooperlake.dll",
        "ggml-cpu-haswell.dll",
        "ggml-cpu-icelake.dll",
        "ggml-cpu-ivybridge.dll",
        "ggml-cpu-piledriver.dll",
        "ggml-cpu-sandybridge.dll",
        "ggml-cpu-sapphirerapids.dll",
        "ggml-cpu-skylakex.dll",
        "ggml-cpu-sse42.dll",
        "ggml-cpu-x64.dll",
        "ggml-cpu-zen4.dll",
        "LICENSE-LLVM-OpenMP",
      ],
    },
    {
      name: "cudart-llama-bin-win-cuda-13.5-x64.zip",
      url: "https://github.com/ggml-org/llama.cpp/releases/download/b13098/cudart-llama-bin-win-cuda-13.5-x64.zip",
      sha256: "c2bf4cc202bfbaaa7a0b75f5082457c3811326947bb216059b72839d844e9cba",
      // The three files of NVIDIA CUDA Toolkit EULA, Attachment A, that
      // llama-server loads: the CUDA runtime and cuBLAS.
      entries: ["cudart64_13.dll", "cublas64_13.dll", "cublasLt64_13.dll"],
    },
  ],
  /** The OpenMP license, which keeps the name the bundle gives it. */
  licenseEntry: "LICENSE-LLVM-OpenMP",
  licenseName: "llama-server-LICENSE-LLVM-OpenMP",
  /** The notice the repository holds (llama.cpp's MIT license, NVIDIA's terms). */
  notice: "notices/llama-server-NOTICE.txt",
  noticeName: "llama-server-NOTICE.txt",
};

async function sha256File(path) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(path), hash);
  return hash.digest("hex");
}

/** Downloads `url` to `path`, through a temporary file renamed only once its digest is right. */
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

/** Extracts the `entries` of `archive` (a zip) into `folder`. */
function extract(archive, folder, entries) {
  // Windows 10 and later ship bsdtar, which reads zip; the `tar` that Git
  // puts first in the PATH of a runner may not.
  const tar =
    process.platform === "win32"
      ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe")
      : "unzip";
  const args =
    process.platform === "win32"
      ? ["-xf", archive, "-C", folder, ...entries]
      : ["-q", "-o", archive, "-d", folder, ...entries];
  const result = spawnSync(tar, args, { stdio: "inherit" });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`${tar} failed with status ${result.status}`);
  }
}

/**
 * The files of `release` in `folder/files`, downloaded, checked and extracted
 * from each archive whose files are not all there already. Returns their names.
 * The archives are deleted: they hold 770 MB the job does not need again.
 */
export async function fetchFiles(folder, release = RELEASE) {
  const target = join(folder, "files");
  await mkdir(target, { recursive: true });
  const names = [];
  for (const archive of release.archives) {
    names.push(...archive.entries);
    if (archive.entries.every((name) => existsSync(join(target, name)))) {
      continue;
    }
    const zip = join(folder, archive.name);
    await download(archive.url, zip, archive.sha256);
    try {
      extract(zip, target, archive.entries);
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
  const binaries = join(tauriFolder, "binaries");
  const resources = join(tauriFolder, "resources", "llama-server");
  await mkdir(binaries, { recursive: true });
  await mkdir(resources, { recursive: true });
  await copyFile(join(target, "llama-server.exe"), join(binaries, `llama-server-${TRIPLE}.exe`));
  const bundled = {};
  for (const name of names) {
    if (name === "llama-server.exe") {
      continue;
    }
    const bundledName = name === release.licenseEntry ? release.licenseName : name;
    await copyFile(join(target, name), join(resources, bundledName));
    bundled[`resources/llama-server/${bundledName}`] = bundledName;
  }
  if (!existsSync(join(tauriFolder, release.notice))) {
    throw new Error(`${release.notice} is missing: the bundle must carry the notices`);
  }
  bundled[release.notice] = release.noticeName;
  return { externalBin: ["binaries/llama-server"], resources: bundled };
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
