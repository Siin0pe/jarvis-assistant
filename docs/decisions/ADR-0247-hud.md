# ADR-0247: HUD

## Decision

Tauri and Svelte, display only: the HUD receives events and sends commands. Types are written once in Rust and the TypeScript ones are generated. Full state at the start and after falling behind. Closing the window brings back the orb; only « Quit » stops Jarvis. No window opens by itself.

## Why

A screen that holds no rule cannot be the weak point, and can be redrawn without touching behaviour.

## Safeguards

- Each window has only the rights it uses.
- The page is untrusted: a command carries only what you can say yourself.
- HTML from a plugin or the model is never shown.
- A plugin page is sandboxed: no network, no access to the HUD, only its own tools, through the permissions; the HUD sets its identity and bounds its calls.
- The orb sends a closed list of commands, none of which starts a turn or a tool.
- Nothing starts with the computer without your yes, and only for your account.
- A plugin's page opens a screen of Jarvis only on your click.
