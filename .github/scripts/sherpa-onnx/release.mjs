// Data leaf: the sherpa-onnx static libraries and the files of the voice
// tests (JAR-81), with the rule that picks the archive of a system, which
// lives with its data (JAR-288, the `squares` model: a leaf imports nothing
// and is tested alone).
//
// Digests: the GitHub release's asset digests, checked against a download
// (JAR-81); `silero_vad_v5.onnx` and the recording have no digest on GitHub,
// theirs was computed from a download. The voice archive is the one
// `models.lock` names, and the test `linked_library_is_the_locked_release` of
// `jarvis-voice` fails when the libraries differ from `Cargo.lock`'s release.

/**
 * Release of the libraries: the `sherpa-onnx-sys` version that `Cargo.lock`
 * holds.
 */
export const VERSION = "2.0.3";

const RELEASES = "https://github.com/k2-fsa/sherpa-onnx/releases/download";

// Static libraries per system Jarvis targets (ADR-0014). On Windows the `MD`
// build, which uses the dynamic C runtime as Rust does; the build script's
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

/** Models and audio of the ignored tests of `jarvis-voice`, from sherpa-onnx's `asr-models` release. */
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
 * @throws {Error} When Jarvis does not target the system.
 */
export function archiveFor(platform, arch) {
  const archive = ARCHIVES[`${platform}-${arch}`];
  if (!archive) {
    throw new Error(`no sherpa-onnx static libraries for ${platform} ${arch}: Jarvis targets Windows x64, Linux x64 and macOS arm64`);
  }
  return { ...archive, url: `${RELEASES}/v${VERSION}/${archive.name}.tar.bz2` };
}
