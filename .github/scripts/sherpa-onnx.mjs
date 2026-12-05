// Downloads the sherpa-onnx static libraries and the models of the voice tests
// (JAR-81, ADR-0025), each checked by SHA-256 before use.
//
// The `sherpa-onnx-sys` build script downloads its libraries itself, with no
// checksum, into `target/sherpa-onnx-prebuilt/`. In CI that folder is also
// unsafe to keep: `Swatinem/rust-cache` deletes the files of target folders it
// does not know but keeps the folders, and the build script then takes the
// empty `lib/` folder it finds for the libraries. So CI builds with
// `SHERPA_ONNX_LIB_DIR` pointing at the libraries this script extracts, in a
// folder kept by its own cache (`.github/actions/sherpa-onnx`).
//
// Usage: node .github/scripts/sherpa-onnx.mjs <folder>
//
// Prints the variables to set for cargo and the tests; in GitHub Actions
// (`GITHUB_ENV` set), also adds them to the environment of the next steps.
// Files already in <folder> with the right digest are kept: a run restored from
// the cache downloads nothing.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream, existsSync } from "node:fs";
import { appendFile, mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath, pathToFileURL } from "node:url";

/** Release of the libraries; must be the `sherpa-onnx-sys` version that `Cargo.lock` holds. */
export const VERSION = "2.0.3";

const RELEASES = "https://github.com/k2-fsa/sherpa-onnx/releases/download";

// Static libraries per system Jarvis targets (ADR-0014). Digests: the GitHub
// release's asset digests, checked against a download (JAR-81).
const ARCHIVES = {
  "linux-x64": {
    name: `sherpa-onnx-v${VERSION}-linux-x64-static-lib`,
    sha256: "f927e695d29b8c7ea3fda97eed215204b210fd57f9faf990a93377bac098ad57",
  },
  "darwin-arm64": {
    name: `sherpa-onnx-v${VERSION}-osx-arm64-static-lib`,
    sha256: "c86468ad8f79b679550f0865cc1a67747f58b8cc8780623ed7d8367fd4b541a3",
  },
  "win32-x64": {
    name: `sherpa-onnx-v${VERSION}-win-x64-static-MT-Release-lib`,
    sha256: "2dfaeacf899e8d21584caab54a55933b481b5dccbb3615e92daecc6f0618e781",
  },
};

/**
 * Models and audio of the ignored tests of `jarvis-voice`, from sherpa-onnx's
 * `asr-models` release. `silero_vad_v5.onnx` has no digest on GitHub: its
 * SHA-256 was computed from a download (JAR-81).
 */
export const TEST_FILES = [
  {
    variable: "JARVIS_TEST_SILERO_VAD",
    name: "silero_vad_v5.onnx",
    url: `${RELEASES}/asr-models/silero_vad_v5.onnx`,
    sha256: "6b99cbfd39246b6706f98ec13c7c50c6b299181f2474fa05cbc8046acc274396",
  },
  {
    variable: "JARVIS_TEST_SPEECH_WAV",
    name: "test_silero_vad.wav",
    url: `${RELEASES}/asr-models/test_silero_vad.wav`,
    sha256: "89f17d9c94c4b31eb320f424628bcbc920abaddbee6e2760fd868bfb1d9a2e47",
  },
];

/**
 * Returns the static library archive of a system.
 *
 * @param {string} platform `process.platform`.
 * @param {string} arch `process.arch`.
 * @returns {{ name: string, url: string, sha256: string }}
 */
export function archiveFor(platform, arch) {
  const archive = ARCHIVES[`${platform}-${arch}`];
  if (!archive) {
    throw new Error(`no sherpa-onnx static libraries for ${platform} ${arch}: Jarvis targets Windows x64, Linux x64 and macOS arm64`);
  }
  return { ...archive, url: `${RELEASES}/v${VERSION}/${archive.name}.tar.bz2` };
}

/**
 * Returns the version of a package that a `Cargo.lock` holds.
 *
 * @param {string} lock Text of `Cargo.lock`.
 * @param {string} name Package name.
 * @returns {string}
 */
export function lockedVersion(lock, name) {
  const versions = [];
  for (const block of lock.split(/\r?\n\[\[package\]\]\r?\n/).slice(1)) {
    const lines = block.split(/\r?\n/);
    if (lines.includes(`name = "${name}"`)) {
      const version = lines.find((line) => line.startsWith("version = "));
      versions.push(version?.slice('version = "'.length, -1));
    }
  }
  if (versions.length !== 1 || !versions[0]) {
    throw new Error(`Cargo.lock: expected one version of ${name}, found ${JSON.stringify(versions)}`);
  }
  return versions[0];
}

/**
 * Fails unless the libraries this script downloads are the ones Cargo expects.
 *
 * @param {string} lock Text of `Cargo.lock`.
 */
export function checkVersion(lock) {
  const locked = lockedVersion(lock, "sherpa-onnx-sys");
  if (locked !== VERSION) {
    throw new Error(
      `Cargo.lock holds sherpa-onnx-sys ${locked} but this script downloads ${VERSION}: update VERSION and the digests in .github/scripts/sherpa-onnx.mjs`,
    );
  }
}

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

/** Keeps `path` when its digest is right, downloads it otherwise. */
async function fetchFile(url, path, sha256) {
  if (existsSync(path) && (await sha256File(path)) === sha256) {
    return;
  }
  await download(url, path, sha256);
}

function extract(archive, folder) {
  // Windows 10 and later ship bsdtar, which reads bzip2; the `tar` that Git
  // puts first in the PATH of a runner may not.
  const tar = process.platform === "win32" ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
  const result = spawnSync(tar, ["-xjf", archive, "-C", folder], { stdio: "inherit" });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`${tar} failed with status ${result.status}`);
  }
}

/**
 * Extracts the libraries in `folder` unless a complete extraction of the same
 * archive is there, and returns their folder.
 */
async function fetchLibraries(folder) {
  const archive = archiveFor(process.platform, process.arch);
  const libDir = join(folder, archive.name, "lib");
  // Written last: its presence means the extraction finished.
  const marker = join(folder, archive.name, ".sha256");
  if (existsSync(marker) && (await readFile(marker, "utf8")) === archive.sha256) {
    return libDir;
  }
  await rm(join(folder, archive.name), { recursive: true, force: true });
  const path = join(folder, `${archive.name}.tar.bz2`);
  await download(archive.url, path, archive.sha256);
  try {
    extract(path, folder);
  } finally {
    // The archive is not needed once extracted, and the cache would keep it.
    await rm(path, { force: true });
  }
  await writeFile(marker, archive.sha256);
  return libDir;
}

async function main() {
  const [folderArgument] = process.argv.slice(2);
  if (!folderArgument) {
    throw new Error("usage: node .github/scripts/sherpa-onnx.mjs <folder>");
  }
  const root = resolve(fileURLToPath(import.meta.url), "../../..");
  checkVersion(await readFile(join(root, "Cargo.lock"), "utf8"));

  const folder = resolve(folderArgument);
  await mkdir(folder, { recursive: true });
  const variables = { SHERPA_ONNX_LIB_DIR: await fetchLibraries(folder) };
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
