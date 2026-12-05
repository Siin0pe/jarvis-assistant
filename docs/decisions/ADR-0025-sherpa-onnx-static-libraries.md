# ADR-0025: sherpa-onnx linked statically, its libraries checked in CI

- Status: Accepted
- Date: 2026-12-05
- Tickets: JAR-81 (question 8 of the voice spike JAR-42)

## Context

The voice chain runs its models through sherpa-onnx (spec §6.1): Silero VAD, the speech
recognition model and Piper. The official Rust crates, `sherpa-onnx` and `sherpa-onnx-sys`
2.0.3 (the latest stable release on crates.io, 2026-11-22), wrap the C API of prebuilt native
libraries. The build script of `sherpa-onnx-sys` (read for this decision):

- links them **statically** (feature `static`, the default) or **dynamically** (`shared`);
- takes them from `SHERPA_ONNX_LIB_DIR` when it is set, from an archive in
  `SHERPA_ONNX_ARCHIVE_DIR`, or else **downloads** the release archive from GitHub, with no
  checksum, into `target/sherpa-onnx-prebuilt/`, and reuses any `lib/` folder it finds there;
- in `shared` mode, copies the libraries next to the binaries and adds an rpath (`$ORIGIN`,
  `@loader_path`): a release would have to ship `onnxruntime` and `sherpa-onnx-c-api` with the
  executable on each system.

Archive sizes of 2.0.3 (GitHub release assets):

| System | Static | Shared |
|---|---|---|
| Windows x64 (`MT-Release`) | 127.6 MB | 8.6 MB |
| Linux x64 | 24.3 MB (142 MB extracted) | 10.1 MB (32 MB extracted) |
| macOS arm64 | 22.1 MB | 9.0 MB |

Two facts about CI:

- `Swatinem/rust-cache` cleans `target/` before saving: in a folder that is not a Cargo profile
  it deletes the files and keeps the folders (`cleanTargetDir`, read at the pinned commit). A
  restored cache would hold an empty `target/sherpa-onnx-prebuilt/<archive>/lib/`, which the
  build script takes for the libraries: the link fails.
- The Rust caches already take about 4.6 GB per change of a Cargo manifest (JAR-50).

## Decision

1. **`jarvis-voice` links sherpa-onnx statically** (`sherpa-onnx = { version = "2.0.3",
   default-features = false, features = ["static"] }`). The ONNX Runtime that sherpa-onnx
   ships (1.28.2 in 2.0.3) is inside the executable: nothing to ship beside it, no library
   search path to get wrong on any system, and the same build on the three systems. Kobi, a
   project of the same author, builds this way on the three CI systems and on the reference
   machine.
2. **CI builds with `SHERPA_ONNX_LIB_DIR`**, never with the build script's download. The script
   `.github/scripts/sherpa-onnx.mjs` downloads the static archive of the running system, checks
   its SHA-256 (the release's asset digest), extracts it, and refuses to run when `Cargo.lock`
   holds another `sherpa-onnx-sys` version than the one its digests are for. The composite
   action `.github/actions/sherpa-onnx` keeps the extracted folder in its own cache entry per
   system, saved on `main` only, whose key is the hash of that script: it changes only with a
   sherpa-onnx release, never with the Cargo manifests, and the cache cleanup deletes a
   superseded entry. Measured: 117 MB on Windows, 28 MB on Linux, 23 MB on macOS. Every job
   that compiles `jarvis-voice` runs this action before its first cargo command.
3. **Local builds** may let the build script download the libraries (the default, unchecked),
   or run the same script and set the variables it prints (`docs/setup.md`).
4. **The voice tests that need a model** are ignored by default and run in CI by a separate step
   of the three Rust jobs: the same script downloads and checks Silero VAD v5 and a test
   recording from sherpa-onnx's `asr-models` release.

## Consequences

- The Rust jobs of the three systems compile, lint and test `jarvis-voice`; a test loads Silero
  VAD v5 and finds the speech of a 60 s recording on each system.
- Test binaries of `jarvis-voice` and the application grow by the static ONNX Runtime.
- On Windows the static libraries use the static C runtime (`MT-Release`, the only Windows
  build the crate downloads) and Rust the dynamic one: the linker warns LNK4098. The build script
  of `jarvis-voice` links its binaries with `/NODEFAULTLIB:libcmt`, so the dynamic C runtime
  serves both. A build script's link argument reaches only its own package: the application
  passes the same argument once it links `jarvis-voice` (giving it to every Windows binary
  through `.cargo/config.toml` left `__chkstk` unresolved in `jarvis-shell`).
- `sherpa-onnx-sys`'s build dependencies (`ureq`, `rustls`, `zip`, `bzip2`) are compiled even
  though CI never uses its download; their licenses (ISC, CDLA-Permissive-2.0, bzip2-1.0.6,
  BSD-2-Clause) are allowed in `deny.toml` for those crates only.
- A Renovate update of `sherpa-onnx` fails CI until `VERSION` and the digests of the script are
  updated, and a test checks that the linked library reports the version `Cargo.lock` holds,
  since `SHERPA_ONNX_LIB_DIR` is not checked by the build script.
- A second ONNX Runtime for openWakeWord (crate `ort`) is not added. `ort` has no stable
  release (2.0.0-rc.15 is the latest), which ADR-0008 forbids. Technically, `ort` 2.0.0-rc.15
  with `load-dynamic` loads the `libonnxruntime.so` of sherpa-onnx's *shared* 2.0.3 archive
  (ONNX Runtime 1.28.2, needs glibc 2.16) on the reference machine (Debian 12, glibc 2.36) and
  runs openWakeWord's three models, also in the same process as the static sherpa-onnx; on
  Windows, a second `onnxruntime.dll` loaded by full path would live beside the static copy
  (PE imports are per module), at the cost of a second runtime in memory: not measured, no
  Windows machine. The wake word ticket decides (JAR-75, JAR-12): sherpa-onnx's
  `KeywordSpotter` needs no second runtime.

## Sources

- [`sherpa-onnx`](https://crates.io/crates/sherpa-onnx) and `sherpa-onnx-sys` 2.0.3 on
  crates.io: `build.rs` (link modes, `SHERPA_ONNX_LIB_DIR`, `SHERPA_ONNX_ARCHIVE_DIR`, download
  to `target/sherpa-onnx-prebuilt`).
- [sherpa-onnx release v2.0.3](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.3): asset
  sizes and SHA-256 digests; `asr-models` release for the Silero VAD model and recording.
- [`Swatinem/rust-cache` `src/cleanup.ts`](https://github.com/Swatinem/rust-cache/blob/d1527c8f67ef9af357290475d4af4b0fab8f12e0/src/cleanup.ts),
  at the commit pinned in `ci.yml`.
- [`ort` on crates.io](https://crates.io/crates/ort): versions, all release candidates.
- [ADR-0008](ADR-0008-dependency-version-policy.md), [ADR-0014](ADR-0014-windows-linux-macos.md).
