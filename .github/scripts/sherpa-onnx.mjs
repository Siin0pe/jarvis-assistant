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

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream, existsSync } from "node:fs";
import { appendFile, mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { pathToFileURL } from "node:url";

/**
 * Release of the libraries: the `sherpa-onnx-sys` version that `Cargo.lock`
 * holds. The test `linked_library_is_the_locked_release` of `jarvis-voice`
 * fails when they differ.
 */
export const VERSION = "2.0.3";

const RELEASES = "https://github.com/k2-fsa/sherpa-onnx/releases/download";

// Static libraries per system Jarvis targets (ADR-0014). Digests: the GitHub
// release's asset digests, checked against a download (JAR-81). On Windows the
// `MD` build, which uses the dynamic C runtime as Rust does; the build script's
// own download is the `MT` one (ADR-0025).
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
    name: `sherpa-onnx-v${VERSION}-win-x64-static-MD-Release-lib`,
    sha256: "4187678699067d486950717c1e667b2e9a59aef83106a0e8a12328ffb750adf2",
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
 * Model archives of the ignored tests, unpacked in <folder>: the variable
 * names the archive's top folder. Digests: the same as `models.lock`.
 */
export const TEST_ARCHIVES = [
  {
    // The French voice of the speech engine (JAR-99, ADR-0032).
    variable: "JARVIS_TEST_VOICE_FR",
    name: "vits-coqui-fr-css10",
    url: `${RELEASES}/tts-models/vits-coqui-fr-css10.tar.bz2`,
    sha256: "a11143ec2420583466bada28e194494134900761dc4147ac9305857754976699",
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
    extract(path, folder);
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
