# ADR-0014: Jarvis runs on Windows, Linux and macOS

- Status: Accepted; the llama-server process item of its state of the port, and its launcher tests on Windows only, superseded by [ADR-0020](ADR-0020-llama-server-kill-on-linux-and-macos.md), which also notes that the application uses `jarvis-storage` since JAR-60; its state of the port is supplemented for the HUD's windows by [ADR-0044](ADR-0044-hud-windows-per-system.md); its macOS part (macOS built and tested by CI, its jobs and development bundle) superseded by [ADR-0069](ADR-0069-macos-out-of-ci.md)
- Date: 2026-12-03
- Tickets: JAR-39
- Supersedes: [ADR-0001](ADR-0001-windows-only.md) (Windows only for now)

## Context

ADR-0001 restricted Jarvis to Windows 10 and 11, x64, to avoid multiplying the work from the
start. The scoping note ([docs/research/multi-os-port.md](../research/multi-os-port.md)) shows the
core is already portable by design: everything that touches the system sits behind a trait with a
`#[cfg(windows)]` implementation, and after JAR-5 the whole `jarvis-model` crate but one module is
platform-neutral. Tauri 2, tokio, `rusqlite` (bundled), `rmcp`, llama.cpp, sherpa-onnx and the
spec's fallbacks (OOXML, IMAP/SMTP, CalDAV/`.ics`) are cross-platform. The repository is public,
so Linux and macOS CI runners are free. The team has decided to port now: the port starts with
this ticket (JAR-39), which brings the CI to Linux and macOS and builds a development package per
system from CI.

## Decision

Jarvis targets **Windows 10/11 x64, Linux x86_64 and macOS aarch64**. Windows stays the reference
platform until the port is done: Linux and macOS build, pass the Rust checks and get a development
bundle, but some functions are still Windows-only (see Consequences). From now on:

- Every ticket keeps all three systems working; a feature that cannot exist on a system (driving
  Word through COM, Outlook) falls back to the cross-platform alternative the spec already plans
  (OOXML, IMAP/SMTP, CalDAV) and says so in its ticket.
- CI runs the Rust checks (clippy, tests, doc) on `ubuntu-latest` and `macos-latest` in addition to
  `windows-latest`, and builds a development bundle per system on every push to `main` and on every
  pull request that changes the Rust or frontend inputs (the change detector skips the others). Linux and macOS jobs
  start **non-blocking** and become required once stable.
- Development bundles (built by CI, not from a release tag) are published as workflow
  artifacts; release-tagged builds and signed releases are a later ticket (distribution).

### Convention for OS-specific code (carried over from ADR-0001)

- Code that touches the operating system sits behind a **trait** shared by the rest of the crate
  or plugin. The trait describes a capability the caller needs (for example "send a command to the
  core", "edit a paragraph"), not a copy of one system's API.
- Each system's implementation lives in its own submodule compiled only there, for example
  `#[cfg(windows)]`, `#[cfg(target_os = "linux")]`, `#[cfg(target_os = "macos")]`:

  ```
  crates/jarvis-process/src/system.rs              // selects the adapter of the system being built
  crates/jarvis-process/src/system/contract.rs     // trait System, used by the rest of the crate
  crates/jarvis-process/src/system/windows.rs      // #[cfg(windows)] job object
  crates/jarvis-process/src/system/linux.rs        // #[cfg(target_os = "linux")] process group
  ```
- Business code never names a system. When an existing trait already describes the capability
  (`keyring_core::CredentialStore` for secrets, `Launcher` and `ServerProcess` for llama-server),
  the adapter picks the system's implementation behind one constructor (`Secrets::system()`,
  `SystemLauncher`) and no new trait is added.
- No stub or empty folder is written for a system whose implementation is not decided; a missing
  implementation is a compile error or a documented degraded function, never a silent one.

## Consequences

- [ADR-0001](ADR-0001-windows-only.md) is superseded; its platform scope is void, its code
  convention above is kept.
- The five required checks on `main` keep their Windows jobs; Linux and macOS jobs are added
  alongside and are promoted to required checks once stable (ruleset and branch protection updated
  together).
- State of the port after JAR-39:
  - **Data folder**: already portable (`dirs::data_local_dir()`: `%LOCALAPPDATA%`,
    `$XDG_DATA_HOME` or `~/.local/share`, `~/Library/Application Support`).
  - **Secrets**: `Secrets::system()` opens the Credential Manager, the Secret Service or the
    Keychain, with no file fallback; a missing or unreachable service is an error. Nothing
    constructs it at startup yet: the application does not use `jarvis-storage` so far.
  - **llama-server's process**: the Windows job object kills it and everything it starts, even
    after a crash of Jarvis. On Linux and macOS only llama-server itself is killed, when its handle
    is dropped or killed; it outlives a crashed Jarvis (JAR-49). The launcher tests run on Windows
    only.
  - **CLI channel**: not built on any system (JAR-11).
  - **Bundles**: `tauri.conf.json` targets NSIS; the Linux and macOS jobs ask for `deb` and `dmg`
    explicitly. Neither is signed.
- The remaining Windows-specific parts are ported ticket by ticket, listed in the port note.
- Installers, signing and notarization per system, and release-tagged builds, stay in the
  distribution tickets (JAR-35 to JAR-37); this ticket only ships development bundles.

## Sources

- JAR-39 and the port note
  [docs/research/multi-os-port.md](../research/multi-os-port.md).
- Project specification, §1.3 and ENF-08.
