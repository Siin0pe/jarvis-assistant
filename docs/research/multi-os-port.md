# Multi-OS port plan (JAR-39)

The port to Linux and macOS is decided: [ADR-0014](../decisions/ADR-0014-windows-linux-macos.md)
supersedes [ADR-0001](../decisions/ADR-0001-windows-only.md) and keeps its convention for
OS-specific code. JAR-39 starts the port: CI on Linux and macOS and a development bundle per
system; the Windows-specific parts below are ported by the tickets linked from the ticket. This
note is the working plan; re-check a lead against its primary source when its ticket starts.

## Systems targeted

| System | Order | Why |
|---|---|---|
| Linux x86_64 (X11 first, Wayland second) | 1st if a port is decided | Free CI runners, the dev tooling is familiar, and Jarvis's core (protocol, storage, model server) needs nothing Windows-specific |
| macOS aarch64 (Apple silicon) | 2nd | Free CI runners on a public repository, but signing and notarization cost money and screen capture needs ScreenCaptureKit permissions |
| Mobile | not scoped | Tauri 2 supports iOS and Android, but the voice chain and the desktop integrations (Office, screen, CLI) do not apply |

## What is already cross-platform

Verified against the crates Jarvis uses (see [ADR-0001](../decisions/ADR-0001-windows-only.md) and the
project specification): Tauri 2, tokio, `jarvis-protocol`, SQLite (`rusqlite` bundled), `rmcp`,
`llama-server` (llama.cpp), sherpa-onnx, and the spec's fallbacks (OOXML editing, IMAP/SMTP,
CalDAV/`.ics`). `jarvis-model` is platform-neutral: starting and killing a process per system
lives in `jarvis-process` (`crates/jarvis-process/src/windows.rs`, `unix.rs`,
`linux.rs`, and the adapters of `system/`).

## What is Windows-specific, and its replacement

| Part | Windows today | Linux / macOS replacement | Cost | Sources |
|---|---|---|---|---|
| CLI channel (JAR-11) | Named pipe | Unix domain socket (`std::os::unix::net`) | S | Confirmed: [std docs](https://doc.rust-lang.org/std/os/unix/net/struct.UnixListener.html) |
| Secrets (JAR-4) | Credential Manager (`windows-native-keyring-store`) | Done by JAR-39: `Secrets::system()` picks the Secret Service (Linux) or the Keychain (macOS); nothing constructs it at startup yet | S | Confirmed: [keyring on docs.rs](https://docs.rs/keyring-lib/latest/keyring/) |
| Data folder (JAR-4) | `%LOCALAPPDATA%\Jarvis` | Already portable: `dirs::data_local_dir()` gives the XDG folder and `~/Library/Application Support` | S | Confirmed: [XDG spec](https://specifications.freedesktop.org/basedir-spec/latest/), [Apple FNS](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/MacOSXDirectories/MacOSXDirectories.html) |
| Protected folders (JAR-8) | `C:\Windows`, `Program Files`… | Done by JAR-122: lists for Linux (FHS) and macOS (System Integrity Protection), [ADR-0028](../decisions/ADR-0028-protected-folders-asked.md) | S | Confirmed: [FHS 3.0](https://refspecs.linuxfoundation.org/FHS_3.0/fhs/index.html), [Apple SIP](https://support.apple.com/102149) |
| Process kill guarantee (JAR-5) | Job object kills `llama-server` with Jarvis | Done by JAR-49, through `process-wrap`: Linux and macOS start it in its own process group, killed on drop or `kill`, and right after `llama-server` exits so nothing it started survives it (JAR-70); Linux adds `PropagateThreadDeath` (`PR_SET_PDEATHSIG`, `SIGKILL`) from a starting thread that lives as long as Jarvis, since the signal is tied to the thread; macOS has no parent-death signal | M | Confirmed: [man-pages prctl](https://man7.org/linux/man-pages/man2/prctl.2.html); caution: after a crash of Jarvis on macOS, `llama-server` keeps the VRAM until killed manually |
| Launcher tests (JAR-5) | `cmd`, Windows only | Done by JAR-49: `sh` tests on Linux and macOS (exit code, key, `kill`, whole tree on drop); on Linux, also death with a killed Jarvis and a launching thread that ends | S | repository choice |
| `llama-server` sidecar (JAR-35) | CUDA build | Linux CUDA/Vulkan, macOS Metal | M | Confirmed: [llama.cpp README](https://github.com/ggml-org/llama.cpp) (build per backend) |
| Voice (JAR-12 to JAR-16) | sherpa-onnx prebuilt libs downloaded at build time | same mechanism per system; microphone capture through CPAL | M | Caution: see [voice.md](voice.md), [distribution.md](distribution.md) |
| Screen capture (JAR-25) | Windows Graphics Capture | X11 grab / PipeWire portal (Wayland), ScreenCaptureKit (macOS) | L | To prototype: per-system APIs and permissions |
| Selected text (JAR-32) | UI Automation + clipboard | AT-SPI (Linux), Accessibility API (macOS) | L | To prototype |
| Global shortcuts, transparent HUD (JAR-12, JAR-19) | Tauri on Windows | Tauri global-shortcut plugin; Wayland behaviour unverified | M | To prototype: verify under Wayland and macOS |
| Office (JAR-26 to JAR-28) | COM, track changes | OOXML only, closed files, no live track changes | already spec'd | spec fallback |
| Mail, agenda (JAR-29 to JAR-31) | Outlook COM | IMAP/SMTP, CalDAV/`.ics` | already spec'd | spec fallback |
| Installer, signing, updates (JAR-35, JAR-36) | NSIS, Authenticode | AppImage/deb (Linux); dmg + notarization (macOS) | L | Confirmed: [tauri-action](https://github.com/tauri-apps/tauri-action) bundles per OS; caution: macOS notarization needs an Apple Developer Program membership |

S = small (days), M = medium (a week), L = large (weeks). Sizes are orders of magnitude for
prioritization, not estimates to plan from.

## CI multi-OS

The port starts with CI: it is what proves a system works and keeps it working. The five Windows
required checks (Rust, Frontend, MSRV, Supply chain, Tauri build) stay; a port adds jobs beside
them, it does not replace them.

- Confirmed: The repository is **public**: standard GitHub-hosted runners — Linux and macOS included — are
  free for public repositories, so multi-OS CI costs no money as long as the repository stays
  public ([Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing)).
  The macOS ×10 and Windows ×2 minute multipliers only matter on private repositories.
- Confirmed: Tauri's Linux build needs `webkit2gtk-4.1`, `libappindicator` and friends, documented per
  distribution ([prerequisites](https://v2.tauri.app/start/prerequisites/)); macOS needs the Xcode
  command line tools.
- Confirmed: Cargo and npm caches per system: `Swatinem/rust-cache` keys on the platform, so `main` holds
  one cache per OS. Measured by JAR-50: about 4.6 GB per change of a Cargo manifest, every job
  and system together, and nothing deleted the superseded entries (13 to 14 GB for a 10 GB limit).
  The coverage job lost its cache and the `Cache cleanup` workflow keeps only the newest entry
  per job and system.
- Confirmed: Third-party actions stay pinned by SHA; `tauri-action` already documents per-OS bundling.

Order, now that the port is decided: (1) CI on Linux and macOS, non-blocking, on crates without
Windows code — delivered by JAR-39 with a development bundle per system; (2) the Tauri build per
system with its bundle, promoted to a required check once stable; (3) `llama-server` and
sherpa-onnx builds per system; (4) required checks per system once stable, ruleset and branch
protection updated together — the Rust and Tauri build jobs were promoted by JAR-50; (5) release artifacts and `latest.json` (later ticket, distribution).

## Degraded functions accepted

On Linux and macOS, Jarvis would lose: live track changes in Word, Outlook driving, the
crash-proof kill of `llama-server` on macOS, and (unverified) reliable global shortcuts under
Wayland. Screen capture and selected text would need system permissions and new prototypes.
Everything else keeps its function.

## Sources

Primary sources only: [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/),
[GitHub Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing),
[keyring ecosystem](https://docs.rs/keyring-lib/latest/keyring/),
[std Unix sockets](https://doc.rust-lang.org/std/os/unix/net/struct.UnixListener.html),
[XDG base directory spec](https://specifications.freedesktop.org/basedir-spec/latest/),
[prctl(2)](https://man7.org/linux/man-pages/man2/prctl.2.html),
[llama.cpp](https://github.com/ggml-org/llama.cpp),
[tauri-action](https://github.com/tauri-apps/tauri-action), plus the project specification (§1.3,
ENF-08) and [ADR-0001](../decisions/ADR-0001-windows-only.md).
