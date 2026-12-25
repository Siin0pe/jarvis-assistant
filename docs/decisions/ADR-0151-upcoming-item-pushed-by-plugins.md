# ADR-0151: What comes next is pushed by plugins and kept by the core

- Status: Proposed
- Date: 2026-12-25
- Ticket: JAR-543
- Completes: [ADR-0136](ADR-0136-display-settings.md) (display settings)

## Context

The full screen shows the next reminder, and later the next calendar event, under the date. It has to be read without the model, show nothing when nothing is to come, keep an outside title out of the logs and be hidden on a shared screen. The core holds no business features (spec §5, principle 1): it cannot read a plugin's file, and polling a tool from the core would put a schedule of its own on every source.

## Decision

1. A plugin pushes its nearest item with a notification, `notifications/jarvis/upcoming` (`{ next: { atMs, title } | null }`, unknown fields refused), relayed like a notice and accepted only with the `notify` permission.
2. The core keeps one value per plugin that runs and publishes `upcoming.changed { next }`, the nearest of them, only when it changes; `status` carries it. A plugin that starts again, fails or is turned off loses its value.
3. A title past 300 characters is cut, never refused: a long title must not leave an older one on screen. A time past the latest a date holds (8.64e15 ms, <https://tc39.es/ecma262/#sec-time-values-and-time-range>) counts as nothing to come.
4. The sender repeats its value: the relay drops a notification when its queue is full. The reminders plugin sends it at each turn of its scheduler, which sleeps a minute at most, with or without a reminder to come. Order is not kept either: the client hands each notification to a task of its own, so two sent together may arrive reversed until the next repeat.
5. The line is hidden by `DisplaySettings.hideUpcoming`, shown by default. The setting changes what the HUD shows and grants no right.
6. `upcoming.changed` is in the widgets' `conversation` scope, the narrowest one that fits: the title is the user's text.

## Consequences

- A new source (the calendar, JAR-633) sends the same notification; neither the core nor the HUD changes.
- A plugin without the `notify` permission cannot show a line.
- A change reaches the screen at once; a lost one within a minute.
- The protocol version rises.

## Sources

- MCP notifications: <https://modelcontextprotocol.io/specification/2025-06-18/basic#notifications>
