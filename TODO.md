# To do

What the repository carries for now and has to drop later, each with the event that allows it. Work to plan goes in Linear, not here. Whoever finishes an entry removes it in the same pull request.

Every version below was checked on 2027-01-02.

## Remove the copy of `rolling-file` (`vendor/rolling-file/`)

- **Why it is here**: `rolling-file` 0.2.0, the latest since 2023, depends on `chrono`, unmaintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)). The copy takes `jiff`.
- **When**: as soon as one of these is true.
  - [ ] A release of [`rolling-file`](https://crates.io/crates/rolling-file) drops `chrono`. Its `main` branch still has it.
  - [ ] A release of [`file-rotate`](https://crates.io/crates/file-rotate) survives a rename that Windows refuses. It has been on `jiff` since 0.9.0, but tried on 2026-12-27 on Windows with a log file held open, 0.9.0, still the latest, panicked at every later write and the logs stopped (`assertion failed: !new_path.exists()`), where `rolling-file` lost no line.
- **How**: delete the folder and its `[patch.crates-io]` line. For `file-rotate`, also change `crates/jarvis-storage/src/logs/files.rs`, whose tests hold a rotated file open.

## Remove the copies without `paste` (`vendor/tokenizers/`, `vendor/pulp/`, `vendor/xn-gemm/`)

- **Why they are here**: they depended on `paste`, unmaintained ([RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436)). The copies take `pastey`.
- **When**:
  - [ ] [`tokenizers`](https://crates.io/crates/tokenizers): 1.0.1, the latest, left `paste` but brings `fxhash`, unmaintained too ([RUSTSEC-2025-0057](https://rustsec.org/advisories/RUSTSEC-2025-0057)), through [`ptr_hash`](https://crates.io/crates/ptr_hash) 2.1.5, the latest. Wait for a release without it, then move `vendor/xn-ptts/` and `vendor/pocket-tts/` to 1.0 and try the French and English voices in the app.
  - [ ] [`pulp`](https://crates.io/crates/pulp): 0.22.3, the latest, still depends on `paste`. The `main` branch, at 0.23.0, takes `pastey`: wait for its release, and for the crates that ask for `pulp` 0.22 to accept it.
  - [ ] [`xn-gemm`](https://crates.io/crates/xn-gemm): 0.20.2, the latest, still depends on `paste`, and so does its `main` branch.
- **How**: delete the folder and its `[patch.crates-io]` lines, then check that `cargo tree -i paste --target all --all-features` finds nothing.

## Remove the copy of `dua-trash` (`vendor/dua-trash/`)

- **Why it is here**: `dua-trash` 0.1.0, the only version, asks for `jiff` 0.2 on Linux beside the workspace's `jiff` 1, and `deny.toml` refuses a crate locked twice. The copy takes `jiff` 1.
- **When**:
  - [ ] A release of [`dua-trash`](https://crates.io/crates/dua-trash) takes `jiff` 1. The `main` branch of [Byron/dua-cli](https://github.com/Byron/dua-cli) still asks for 0.2.18.
- **How**: delete the folder and its `[patch.crates-io]` line.

## Remove the copies of the voice engine (`vendor/xn-ptts/`, `vendor/pocket-tts/`)

- **Why they are here**: neither is on crates.io, and `deny.toml` refuses git dependencies. `vendor/pocket-tts/` is Kyutai's Rust port at 4.0.1, `vendor/xn-ptts/` the fork of `ptts` it pins, a pre-release (0.4.0-rc.3).
- **When**: as soon as one of these is true.
  - [ ] Kyutai's port takes the published [`ptts`](https://crates.io/crates/ptts), 0.10.2 at the latest. At 4.0.2 on its `main` branch, it still pins the fork. `ptts` 0.10.2 read both voices when tried on 2026-12-28, but was slower in a development build and sounded further apart in int8 (JAR-761).
  - [ ] Kyutai publishes its port on crates.io, where `pocket-tts` is another project.
- **How**: replace the copies, listen to the French and English voices in the app, and remove the exception of `ptts` in `.github/scripts/check-prereleases.mjs`.

## Move to TypeScript 7 (`crates/jarvis-shell/package.json`)

- **Why it waits**: `typescript-eslint` 8.79.0, the latest, accepts TypeScript below 6.1 only. `svelte-check` no longer blocks: 4.8.2 accepts 7.1, and TypeScript is at 7.1.2.
- **When**:
  - [ ] A release of [`typescript-eslint`](https://www.npmjs.com/package/typescript-eslint) accepts TypeScript 7.
- **How**: remove the TypeScript rule of `.github/renovate.json`, then raise `typescript`, `typescript-eslint` and `svelte-check` together.

## Start a Windows child inside its job (`crates/jarvis-process/src/windows.rs`)

- **Why it waits**: `process-wrap` starts the process suspended, then puts it in the job that dies with Jarvis. A Jarvis killed in between leaves a process that runs nothing and holds its program open. Windows can start a process already in a job (`PROC_THREAD_ATTRIBUTE_JOB_LIST`), which takes `unsafe` code or an unstable function of Rust today.
- **When**: as soon as one of these is true.
  - [ ] `spawn_with_attributes` of `std::os::windows::process::CommandExt` is stable ([rust-lang/rust#114854](https://github.com/rust-lang/rust/issues/114854)).
  - [ ] A stable library starts the process in its job. `process-wrap` 11.1.0, the latest, does not, and its maintainers declined the request ([watchexec/process-wrap#74](https://github.com/watchexec/process-wrap/issues/74)).
- **How**: start the child in its job in `windows.rs`, then drop the rule "A Windows child can outlive Jarvis suspended" from `crates/jarvis-process/AGENTS.md`.
