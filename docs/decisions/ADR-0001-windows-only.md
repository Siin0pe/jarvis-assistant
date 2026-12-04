# ADR-0001: Windows only for now

- Status: Superseded by [ADR-0014](ADR-0014-windows-linux-macos.md); its convention for OS-specific code is carried over there
- Date: 2026-12-03
- Tickets: JAR-1, JAR-3

## Context

Several planned features rely on Windows: driving Word, PowerPoint, Excel and Outlook through COM, the Windows named pipe for the CLI, the Windows Credential Manager, and the NSIS installer. Supporting several systems from the start would multiply the work and the testing.

## Decision

Jarvis targets Windows 10 and 11, x64 only. A port to other systems may come later. Linux, macOS and mobile are out of scope until then.

## Consequences

- No research or documentation of Linux or macOS specifics for now.
- CI runs on Windows (JAR-3).
- Tauri and most of our dependencies are already cross-platform. Several fallbacks planned by the spec are too: OOXML editing (`zip` + `quick-xml`), IMAP/SMTP mail, CalDAV and `.ics` calendars. Only COM driving of Office and Outlook, the named pipe, the installer, code signing and the protected-folder list are Windows-only.

## Convention for OS-specific code

To keep a later port cheap, from the first ticket on:

- Code that touches the operating system sits behind a **trait** shared by the rest of the crate or plugin. The trait describes a capability the caller needs (for example "send a command to the core", "edit a paragraph"), not a copy of the Windows API.
- The Windows implementation lives in its own submodule, compiled only on Windows with `#[cfg(target_os = "windows")]` (or `#[cfg(windows)]`). For example:

  ```
  crates/jarvis-core/src/ipc/
    mod.rs        // trait used by the rest of the core
    windows.rs    // #[cfg(windows)] named pipe
  plugins/office/src/
    com/          // #[cfg(windows)] Word, PowerPoint, Excel through COM
    ooxml/        // cross-platform
  ```

- No code, empty folder or stub is written for other systems until a port is decided. Porting then mostly means adding one implementation per trait. Leaving the callers untouched is the aim, not a guarantee: implementations can behave differently (COM edits a live document with track changes, OOXML edits a closed file), and callers may need adjusting.
- A port would still need real work beyond these modules: Linux and macOS have no Word or Outlook to drive, so those features would fall back to OOXML, IMAP and CalDAV; and each system needs its own installer, signing and protected-folder list.

## Sources

- Project specification, §1.3 and ENF-08.
