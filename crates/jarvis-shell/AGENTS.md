# AGENTS.md: crates/jarvis-shell/

Rules common to the HUD (Svelte 5, TypeScript) and the Tauri shell of the application. The root [AGENTS.md](../../AGENTS.md) and the theme files of [docs/rules/](../../docs/rules/) apply as well. The HUD's own rules are in [src/AGENTS.md](src/AGENTS.md), the Tauri shell's in [src-tauri/AGENTS.md](src-tauri/AGENTS.md).

## Tauri and HUD rules

- Declare every app command in `src-tauri/build.rs`'s app manifest (`AppManifest::commands`) and grant it by name in `capabilities/` (`allow-command`), or Tauri checks no app command against capabilities. HUD commands to the core go through Tauri's `command`; a new need is a protocol `Command`, not a Tauri command. Only `subscribe` and `feed_ack` differ, for the event feed channel and its acknowledgment ([ADR-0045](../../docs/decisions/ADR-0045-hud-event-feed.md)).
- **Load a plugin's page only in a frame with `sandbox="allow-scripts"`, never with `allow-same-origin`, and read only that frame's messages**: `jarvis-plugin` serves it with CSP `connect-src 'none'`; `call` is checked against manifest tools with the HUD's plugin id, `open` names a `PLACES` entry while focused, no forms (ADR-0089, ADR-0093, ADR-0110; `function-window/host.ts`).
- **A plugin page hears no core event**: `WindowHost` answers each call with one `result` and tells the page `changed`; the page's root takes the frame's `color-scheme`, and the frame shows only once the page answers `ready`, marked `aria-busy` until then so the capture bench waits.
