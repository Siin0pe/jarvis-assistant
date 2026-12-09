# ADR-0069: macOS is no longer built nor tested in CI; Jarvis stays multi-OS by design

- Status: Accepted (2026-12-09, decided by the human)
- Date: 2026-12-09
- Ticket: JAR-256
- Supersedes: the macOS part of [ADR-0014](ADR-0014-windows-linux-macos.md) (macOS aarch64 as a target checked by CI, its jobs and its development bundle)

## Context

[ADR-0014](ADR-0014-windows-linux-macos.md) made Jarvis target Windows, Linux and macOS, and brought two macOS jobs to CI, `Rust (macOS)` and `Tauri build (macOS)`, required on `main` since JAR-50. They cost more than they return:

- Upkeep: the loaded `macos-latest` runners were the source of most timing failures of the voice tests (the rules of AGENTS.md that cite a « loaded macOS runner »), each one a fix or a new bound to write, and a third Rust and Tauri cache per manifest change.
- No release: Jarvis has no Apple signing nor notarization, so a macOS build cannot be shipped, and JAR-251 already decided that releases publish Windows and Linux only.

The human decided on 2026-12-09 to stop building and testing macOS in CI (JAR-256).

## Decision

1. **Jarvis stays multi-OS by design.** ADR-0014's convention for OS-specific code is unchanged: business code never names a system; every need of a system sits behind a trait describing the capability; each system's implementation lives in its own submodule (`#[cfg(windows)]`, `#[cfg(target_os = "linux")]`, `#[cfg(target_os = "macos")]`). No code may make a port to macOS impossible.
2. **Windows is the reference platform.**
3. **Linux is built and tested in CI**: `Rust (Linux)` and `Tauri build (Linux)` stay required checks, and releases ship a Linux package.
4. **macOS is no longer built nor tested**: the `Rust (macOS)` and `Tauri build (macOS)` jobs and their outputs in the change detector are removed, and no release targets macOS. The macOS code stays as it is (its `#[cfg(target_os = "macos")]` modules, `tauri.macos.conf.json`, the per-system adapters), but it may stop compiling without CI seeing it. Whoever ports Jarvis to macOS again first restores the jobs and fixes what broke.

## Consequences

- CI runs two systems: five Windows jobs and two Linux jobs are the required checks on `main`. The ruleset and the branch protection of `main` drop the two macOS checks (a repository setting, changed by the human).
- AGENTS.md's « Keep all three compiling » becomes: Windows and Linux are checked by CI; macOS is not, and no change may make it impossible to port. The lessons that cite macOS CI stay: they hold for a future port.
- `.github/scripts/sherpa-onnx.mjs` keeps its macOS arm64 archive, for a local macOS build.
- Old macOS cache entries are no longer restored; GitHub evicts them after 7 days without use.

## Sources

- [JAR-256](https://linear.app/siin0pe/issue/JAR-256), [JAR-251](https://linear.app/siin0pe/issue/JAR-251).
- [ADR-0014](ADR-0014-windows-linux-macos.md).
