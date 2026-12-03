# ADR-0014: Multi-OS port deferred until the Windows batch is done

- Status: Accepted
- Date: 2026-12-03
- Tickets: JAR-39

## Context

[JAR-39](https://linear.app/siin0pe/issue/JAR-39) asked for a scoping of a Linux and macOS port.
The scoping note ([docs/research/multi-os-port.md](../research/multi-os-port.md)) shows that the
core is already portable by design: everything that touches the system sits behind a trait with a
`#[cfg(windows)]` implementation ([ADR-0001](ADR-0001-windows-only.md)), and after JAR-5 the whole
`jarvis-model` crate but one module is platform-neutral. The CI cost of extra systems would be
zero as long as the repository stays public. The real cost is elsewhere: Office, Outlook and the
crash-proof kill of `llama-server` have no equivalent outside Windows, screen capture and selected
text need per-system prototypes, distribution needs three bundles and an Apple Developer Program
membership, and every ported feature doubles the test matrix.

The Windows batch (model server, agent loop, voice chain, plugins, HUD) is not finished: a port
started now would be maintained against a moving target and delay the product itself.

## Decision

The port to Linux and macOS stays deferred until the Windows batch is done and Jarvis is in
daily use. [ADR-0001](ADR-0001-windows-only.md) is confirmed, not superseded: Windows 10 and 11,
x64, remain the only supported systems.

When the port is revisited, a new ADR supersedes this one and ADR-0001, and the work starts with
the CI multi-OS ticket described in the scoping note.

## Consequences

- No port tickets are created: the scoping note stays in [docs/research/](../research/), where
  leads live until a decision.
- No code, empty folder, stub or `#[cfg(unix)]` module is written for other systems
  ([ADR-0001](ADR-0001-windows-only.md)).
- The required checks on `main` stay the five Windows jobs of JAR-3.
- The OS-specific-code convention of ADR-0001 keeps the future port cheap; it is its only purpose,
  not a step towards an early port.

## Sources

- [JAR-39](https://linear.app/siin0pe/issue/JAR-39) and the scoping note
  [docs/research/multi-os-port.md](../research/multi-os-port.md).
- Project specification, §1.3 and ENF-08.
