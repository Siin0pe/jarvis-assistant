# ADR-0217: No window opens by itself, after a setting or a refusal

- Status: Proposed; amends point 4 of [ADR-0130](ADR-0130-filled-folder-deletion.md) and points 8 and 10 of [ADR-0136](ADR-0136-display-settings.md)
- Date: 2026-12-31
- Ticket: JAR-869

## Context

The core opened a window nobody had asked for: the main window after a `displayMode` or a `minimalView`, and the settings after a folder deletion its switch blocks. Only the model or the user opens a window.

## Decision

1. **A display setting opens nothing.** `settings.set` answers with the new state, the value in use said as such, and that no window was opened: the orb may be up. A mode asked for while the settings or the history are open leaves them open.
2. **A blocked deletion is still refused with no card.** The result names the switch that blocks it and its settings page, `privacy`, which the model may open with `ui.show`. After text from outside in the same turn, the switch is not named, as before.
3. **The `folders` page of `ui.show` is removed** from the core and the HUD: only the refusal asked for it. A function's window still opens « Confidentialité » on the folders.

## Consequences

- The right page of the settings no longer opens by itself.
- From the orb, a display setting changes without being seen until a view is opened.
