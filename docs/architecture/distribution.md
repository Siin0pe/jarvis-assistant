# Continuous integration and updates

How a change is checked and how an installed application is updated.

## Continuous integration

Status: **built**: Windows and Linux jobs, required on `main`; change detection and a cache policy; coverage; nextest.
The `CI` workflow runs for pull requests to `main`, pushes to `main`, and manual runs.
Seven jobs are the required checks on `main`: on Windows, Rust quality and generated protocol files, the frontend, Rust 1.94, dependency policy and Tauri versions, and the complete Tauri/NSIS build;
on Linux (`Rust (Linux)`, `Tauri build (Linux)`), Clippy, the tests and the documentation, and a development package (deb) as a workflow artifact ([ADR-0014](../decisions/ADR-0014-windows-linux-macos.md)). macOS is neither built nor tested ([ADR-0069](../decisions/ADR-0069-macos-out-of-ci.md)).
A non-blocking `Coverage` job measures the tests' line coverage with cargo-llvm-cov on Linux and publishes it in the run's summary and as an HTML and lcov artifact; it is informative only, with no threshold, and never a required check.
Third-party actions are pinned by commit SHA. Each job starts with the in-repo change detector `.github/scripts/ci-changes.mjs` (fail-open, tested with node:test), which skips the business steps a change does not need;
the required job names never change. The Rust jobs also fail on a system `cfg` outside a per-system module (`.github/scripts/check-os-less.mjs`, AGENTS.md, ADR-0014).
Rust caches serve the Rust, MSRV and Tauri build jobs on every system (not the coverage job) and are saved only on `main`;
the `Cache cleanup` workflow deletes the entries a newer one supersedes after each run on `main`, to stay under GitHub's 10 GB limit;
the Supply chain job has no Cargo cache, and the npm cache stays enabled on the Frontend and Tauri build jobs only.
The tests run with cargo-nextest (`.config/nextest.toml`: 30 s per test, 150 s for the ignored real llama-server test, a flaky test fails the run), and the doctests with `cargo test --doc`.
`deny.toml` defines the allowed dependency licenses and sources; [ADR-0011](../decisions/ADR-0011-tauri-version-alignment.md) defines Tauri version alignment.
Renovate proposes the dependency updates for Cargo, npm and GitHub Actions, with the Tauri crates and npm packages in one pull request ([ADR-0019](../decisions/ADR-0019-renovate-dependency-updates.md));
it needs the Mend Renovate GitHub App installed on the repository.
It runs on Monday mornings, groups the minor and patch updates in one pull request, waits 3 days after a release, rebases only on a conflict, holds back versions that need a newer Rust than the MSRV, and still proposes a security fix at any time ([ADR-0021](../decisions/ADR-0021-quieter-renovate.md)).

## Updates

Status: the models' installation **built**;
the release workflow **built** (two channels: a `vX.Y.Z` tag builds a draft GitHub Release with the signed update artifacts, a `vX.Y.Z-beta.N` tag a published prerelease, see `docs/setup.md`), the application's own updates **built**, with the settings' « Mises à jour ».
Spec §6.8.

- `tauri-plugin-updater`, checking `latest.json` from the GitHub release marked "Latest" on the live channel, and `latest-beta.json` from a fixed `beta` Release on the beta channel, ahead of `latest.json` (the beta file is copied there by the release workflow after both systems have built; `releases/latest` only sees Releases that are not pre-releases).
  A beta build also reads `latest.json`, so the stable releases reach it too.
- The NSIS installer speaks French, or English on a system in another language, and names « Jarvis » as its publisher in the system's list of applications. The installer, its uninstaller and its pages carry the app icon: `installerIcon` and `uninstallerIcon` are `icons/icon.ico`, and the header (150 × 57) and sidebar (164 × 314) images are 24-bit BMP drawn from `icons/icon.png` by `crates/jarvis-shell/scripts/installer-images.mjs`, at the sizes of [Tauri's `NsisConfig`](https://v2.tauri.app/reference/config/#nsisconfig) and [NSIS Modern UI 2](https://nsis.sourceforge.io/Docs/Modern%20UI%202/Readme.html); `installer-images.test.mjs` fails when the configuration, a size or a file drifts from the icon.
- The installer and the uninstaller stop every process started from the installation folder before they write or delete a file (`NSIS_HOOK_PREINSTALL` and `NSIS_HOOK_PREUNINSTALL` in `src-tauri/windows/installer-hooks.nsh`): Jarvis first, through Tauri's own check, so that no plugin starts again, then every process whose program lies in the folder, read by `QueryFullProcessImageNameW`, a suspended plugin included (`jarvis-process`). The uninstaller's « Supprimer les données de l'application », unchecked unless it runs with `/DELETEAPPDATA`, also deletes Jarvis's data folder (models, history, settings, logs); an update keeps it. The Windows Tauri build of the CI installs the built installer, updates and uninstalls it with plugins left suspended, and fails when one survives, when a file stays, or when the data is not kept or deleted as asked (`.github/scripts/installer-lifecycle.ps1`).
- The installer carries the shipped plugins ([ADR-0077](../decisions/ADR-0077-plugins-shipped-and-installation-guarded.md)): `.github/scripts/plugins-bundle.mjs` builds the list's servers in release, stages them with their manifests through the release's `--config` file, and lists the built installer, failing the run when one is missing; the Tauri build jobs of the CI do the same on every pull request.
- A `vX.Y.Z` tag on `main` makes GitHub Actions build, sign and publish the installer as a live release (a draft until the release approver publishes it); a `vX.Y.Z-beta.N` tag publishes it directly as a prerelease, and the app's compiled channel is beta.
- Progress is published as `update.state` (checking, downloading, ready with its size and release notes, installed, failed, unavailable); `update.install` restarts at the request or right after the running turn, never during one. The release notes are shown at the first start of a new version only. They are the Release's body, the version's section of `RELEASE_NOTES.md`, written in English for the people who use Jarvis; `release.yml` stops on a tag without one (`.github/scripts/release-notes.mjs`).
- Models are too big for GitHub release files: a `models.lock` manifest (URL, SHA-256, size) drives background downloads, only when a model changes. The manifest and its checked, resumable download are **built** (`jarvis-models`).
  **Built** ([ADR-0047](../decisions/ADR-0047-models-installed-by-the-application.md)): the application installs the models with an `app` part itself.
  The core's `ModelInstaller`, started by `Jarvis::start`, reads through the `ModelStore` port (`jarvis-models`' `ModelsFolder` on `<data>/models/`) which models are installed, from each file's size and its record `.<name>.sha256` (no file is hashed again, so an update of Jarvis downloads nothing it has), then downloads the missing ones one at a time, in the manifest's order, each file over one connection, its body hashed and written by a thread of its own fed through a bounded queue, so the network is read while the disk writes ([ADR-0078](../decisions/ADR-0078-model-download-disk-side-and-smoothed-time-left.md)).
  `models.state` carries the whole installation (`checking`, `running`, `paused`, `ready`, `failed`; per model its part, language, status, bytes and size; the totals and the time left at the speed of the last seconds, a time-weighted average), at each change and at most once a second for the bytes;
  the bus keeps the last one for `status` (`CoreStatus.models`). `models.pause` stops the download straight away, keeping its bytes; `models.download` resumes, or tries the failed models again: a failure is never retried by itself.
  The language models and their vision projectors are in `models.lock` ([ADR-0071](../decisions/ADR-0071-language-model-installed-at-first-start.md)), one model per profile of the catalogue;
  the voice does not start again by itself when its models are installed (a restart does).

**Model manifest** (`models.lock` at the repository root, built into `jarvis-models`). TOML, format `version = 1`, unknown fields refused.
Each `[[models]]` entry has an `id` (its folder, `<data>/models/<id>/`), a description, the license as its publisher states it, a home page, for a voice Jarvis speaks with a `[models.voice]` table (`name`, shown in the settings; `lang`, `engine`: `"pocket"` (ADR-0042), `speaker`) and always `app = "voice"`, so every voice the settings list is one Jarvis installs itself, and `[[models.files]]`: `name`, `url`, `size`, `sha256`, and `unpack = "tar_bz2"` for a sherpa-onnx archive, which is then the model's only file and is unpacked without its top folder.
Addresses are `https` (`http` only on the loopback interface, for tests); Hugging Face addresses are pinned to a commit (`check_url` refuses a branch), and a model whose publisher exports it again under the same release asset (Parakeet TDT 0.6B v3) is read from its Hugging Face files at a commit.
A download goes to `<models>/.partial/<id>/<name>.part`, resumes with `Range` after a cut, keeps a file cut short to resume it, refuses and deletes a file longer than the manifest says or with another SHA-256, and starts over a single time when a resume fails (range refused, or the resumed file has another SHA-256);
a redirect to plain `http` is refused; it fails after 30 s to connect or 60 s without a byte, with no overall limit and no retry by itself (the next run resumes);
only a checked, flushed (`sync_all`) file is renamed into place, and an archive is unpacked into a temporary folder that replaces the model's folder (the old one is moved aside and put back if the swap fails), with the archive's SHA-256 written last in `.archive.sha256`.
A lock file (`<models>/.lock`) keeps a second run out of the folder. An optional `app` names what a model is for when the application installs it (`listening`, `voice` with a `[models.voice]` table, `language`, `vision`);
a model without one is a bench's or a choice in the settings.
