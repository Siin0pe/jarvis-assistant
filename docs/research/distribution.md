# CI and distribution (JAR-3, JAR-35 to JAR-37)

## JAR-3 · CI follow-ups

The implemented workflow is in `.github/workflows/ci.yml`; setup and current commands are in [setup.md](../setup.md). The `cargo-nextest` lead was adopted by JAR-56 (tests with nextest, doctests with `cargo test --doc`; see [setup.md](../setup.md)). The leads below remain open:

- Confirmed: sherpa-onnx is linked statically: nothing to ship beside the executable ([ADR-0025](../decisions/ADR-0025-sherpa-onnx-static-libraries.md)).
- Caution: The app does not link `jarvis-voice` yet. Once it does, the Tauri build jobs and the release build must run `.github/actions/sherpa-onnx` first, as the Rust jobs do; otherwise they link the build script's unchecked download.

## JAR-35 to JAR-37 · Releases and updates

Sources: [Tauri updater](https://v2.tauri.app/plugin/updater/), [tauri-action](https://github.com/tauri-apps/tauri-action), [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/).

- Confirmed: Updater keys through the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` environment variables (`.env` files do not work). `bundle.createUpdaterArtifacts: true` makes the bundler produce updater artifacts.
- Confirmed: `tauri-action` uploads the updater JSON (`uploadUpdaterJson`, default `true`). `updaterJsonPreferNsis` defaults to `false`: set it to `true` to point the updater at the NSIS installer.
- Confirmed: The documented workflow grants `permissions: contents: write` to `GITHUB_TOKEN`.
- Confirmed: Windows code signing (Authenticode, what SmartScreen checks) is separate from the updater signature. Documented options: OV certificate; Azure Artifact Signing (formerly Trusted Signing) with `artifact-signing-cli` through `signCommand`; Azure Key Vault with `relic`; any tool through `signCommand`.
- Caution: "Since 2024, an EV Certificate no longer gives your app an immediate reputation with Microsoft SmartScreen."
- To prototype: Lead: unsigned early builds, then Azure Artifact Signing. Check its price and eligibility for an individual.
- Confirmed: The plugin refuses to start without `plugins.updater.pubkey`, so Jarvis registers it only when the build's configuration carries one, and answers `unavailable` otherwise (JAR-36, [ADR-0066](../decisions/ADR-0066-update-manager.md)). The key is injected by the release workflow with `--config`; `tauri.conf.json` has neither the key nor `createUpdaterArtifacts`. `plugins.updater.windows.installMode` is `passive` (the default, written down).
- Confirmed: The endpoint is `https://github.com/Siin0pe/jarvis-assistant/releases/latest/download/latest.json`: only published Releases that are not pre-releases. `require_signed_version` (2.14) rejects a package signed for another version than the endpoint announces; it needs a CLI that records the version in the signature, so it is a follow-up of the release workflow.
- Confirmed: The release ships the CUDA build of llama-server (JAR-252, [ADR-0070](../decisions/ADR-0070-llama-server-cuda-sidecar.md)): llama.cpp b13098, **CUDA 13.5** (Windows driver 580 or later), pinned by SHA-256, as an `externalBin` and resources added by the release's `--config`, in `.github/scripts/llama-server.mjs`. CUDA 13.5 and not 12.4 because the target card is Blackwell (RTX 5080, `sm_120`): llama.cpp's release builds list `120a-real` only from CUDA 12.8 (`ggml/src/ggml-cuda/CMakeLists.txt`, b13098), the 12.4 build stops at the `90-virtual` PTX, and `sm_120a` is in the strings of the 13.5 `ggml-cuda.dll` and not in the 12.4 one. NVIDIA's CUDA Toolkit EULA allows `cudart`, `cublas` and `cublasLt` to be distributed with an application of material added functionality: section 1.1.1 (the grant), 1.1.2 (the requirements) and Attachment A, section 2.6 of the Supplement (the list) of https://docs.nvidia.com/cuda/eula/index.html. llama.cpp's archive has no license file: the MIT text is `notices/llama-server-NOTICE.txt`.
- Caution: The staged CUDA files are 831 MB unpacked (`cublasLt64_13.dll` 499 MB, `ggml-cuda.dll` 226 MB): the installer is not measured yet, and the NSIS and GitHub limits are 2 GB. The 13.5 build holds no code for Maxwell, Pascal or Volta cards. The Linux AppImage ships no model server yet (llama.cpp's Ubuntu builds target glibc 2.39, the AppImage is built on 22.04).
- Confirmed: Beta channel through a second manifest (`latest-beta.json`), built by JAR-254: the tag's suffix picks the channel, and a beta build reads the beta file first, then `latest.json`.
### Release choices (JAR-35, JAR-251, 2026-12-09)

- Confirmed: Releases are GitHub Releases with a static `latest.json` (the updater reads `releases/latest/download/latest.json`), and the beta channel a static `latest-beta.json` on a fixed `beta` Release: no server to run, and the repository is public. A live Release is a draft until a maintainer publishes it, and a beta Release publishes at once as a prerelease; only a published Release that is not a pre-release is « latest ».
- Confirmed: `release.yml` starts on a `v*` tag only, runs in the `release` environment (a maintainer approves each run) and holds the signing key there alone. It refuses a tag that is not on `main` or that is not the app version.
- Confirmed: One source for the version: `[workspace.package]` in `Cargo.toml`. `tauri.conf.json` has no `version`, so Tauri and `tauri-action` read the workspace's, and `check-release-version.mjs` compares it with the tag (and, in the CI of every change, refuses a second `version`).
- Confirmed: The updater is switched on at build time only: `--config` adds `bundle.createUpdaterArtifacts` and `plugins.updater.pubkey` (the repository variable `TAURI_UPDATER_PUBKEY`), so `tauri.conf.json` holds neither (JAR-36 adds the plugin).
- Confirmed: Windows (NSIS) and Linux (AppImage); no macOS release for now.
- Confirmed: No Authenticode signature for now: SmartScreen warns on each version until one is added (SignPath Foundation, free for open source, or a Certum open source certificate at 69 €; JAR-251, step 6). The update signature (minisign) is separate and mandatory.

- To prototype: `models.lock` and background model downloads from Hugging Face with resume (JAR-37).
