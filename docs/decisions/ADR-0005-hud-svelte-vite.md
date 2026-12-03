# ADR-0005: HUD in Svelte 5 + Vite

- Status: Accepted
- Date: 2026-12-02
- Tickets: JAR-1, JAR-17 to JAR-22

## Context

The spec imposes TypeScript + Vite in the Tauri webview, display only. The HUD updates continuously (listening state, streaming answer, tool calls) and has many transitions.

## Decision

- **Svelte 5** (runes mode) on **Vite**, in TypeScript, type-checked by `svelte-check` in strict mode.
- The animated core (orb and full screen) is drawn in **SVG and CSS**, or light WebGL if needed. No 3D engine.
- Animation capped at 30 fps when visible, frozen when the window is hidden or the orb is idle; a reduced-motion option.
- Plugin widgets are mounted in sandboxed iframes.

## Consequences

- No virtual DOM; runes hold the state coming from Rust; transitions, `spring` and `tweened` are built in.
- The HUD holds no business logic: it reads a single store fed by core events and sends commands.
- Widget iframes will need the CSP to allow them (to set when the widget host is built).

## Sources

- [Tauri frontend configuration](https://v2.tauri.app/start/frontend/): Tauri is framework-agnostic and recommends Vite.
- [Svelte: getting started](https://svelte.dev/docs/svelte/getting-started): Svelte with Vite through `vite-plugin-svelte`.
- Project specification, §6.5.
