# To do

What the repository carries for now and has to drop later, each with the event that allows it. Work to plan goes in Linear, not here. Whoever finishes an entry removes it in the same pull request.

## Update `zbus` and remove its exception (`deny.toml`)

- **Why it is here**: `zbus` 5 has a security flaw ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724)), fixed in `zbus` 6.9 only: on Linux, a local program can cut Jarvis off from the session bus. The Tauri plugins `opener` and `single-instance` require `zbus` 5, so `deny.toml` ignores the advisory (JAR-709).
- **When**: as soon as one of these is true.
  - [ ] A fixed `zbus` 5 is published: [z-galaxy/zbus#2264](https://github.com/z-galaxy/zbus/issues/2264).
  - [ ] Stable versions of both plugins take `zbus` 6.9 or later: [tauri-apps/plugins-workspace#3716](https://github.com/tauri-apps/plugins-workspace/issues/3716), with [#3759](https://github.com/tauri-apps/plugins-workspace/pull/3759) for `single-instance`.
- **How**: run `cargo update -p zbus`, or update both plugins, then remove the exception from `deny.toml`. `cargo deny` fails on an exception that matches nothing, so the update cannot be merged without it.

## Remove the copy of `rolling-file` (`vendor/rolling-file/`)

- **Why it is here**: `rolling-file` 0.2.0, the latest since 2023, depends on `chrono`, unmaintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)). The copy takes `jiff`.
- **When**: as soon as one of these is true.
  - [ ] A release of [`rolling-file`](https://crates.io/crates/rolling-file) drops `chrono`.
  - [ ] A release of [`file-rotate`](https://crates.io/crates/file-rotate) survives a rename that Windows refuses. It has been on `jiff` since 0.9.0, but tried on 2026-12-27 on Windows with a log file held open, 0.9.0 panicked at every later write and the logs stopped (`assertion failed: !new_path.exists()`), where `rolling-file` lost no line.
- **How**: delete the folder and its `[patch.crates-io]` line. For `file-rotate`, also change `crates/jarvis-storage/src/logs/files.rs`, whose tests hold a rotated file open.

## Remove the copies without `paste` (`vendor/tokenizers/`, `vendor/pulp/`, `vendor/xn-gemm/`)

- **Why they are here**: they depended on `paste`, unmaintained ([RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436)). The copies take `pastey`.
- **When**:
  - [x] `tokenizers`: 1.0.1, stable since 2026-12-24, no longer depends on `paste`. `vendor/xn-ptts/` and `vendor/pocket-tts/` still ask for 0.23: move both to 1.0, then try the French and English voices in the app.
  - [ ] [`pulp`](https://crates.io/crates/pulp): 0.22.3, the latest on 2026-12-27, still depends on `paste`.
  - [ ] [`xn-gemm`](https://crates.io/crates/xn-gemm): 0.20.2, the latest on 2026-12-27, still depends on `paste`.
- **How**: delete the folder and its `[patch.crates-io]` lines, then check that `cargo tree -i paste --target all --all-features` finds nothing.
