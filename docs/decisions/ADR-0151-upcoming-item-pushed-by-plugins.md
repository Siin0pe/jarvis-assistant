# ADR-0151: What comes next is pushed by plugins and kept by the core

- Status: Proposed; the line under the date, `notifications/jarvis/upcoming`, `upcoming.changed` and `hideUpcoming` superseded by [ADR-0210](ADR-0210-lines-under-the-clock.md)
- Date: 2026-12-25
- Ticket: JAR-543, JAR-633
- Completes: [ADR-0136](ADR-0136-display-settings.md) (display settings)

## Context

The full screen shows the next reminder, and later the next calendar event, under the date. It has to be read without the model, show nothing when nothing is to come, keep an outside title out of the logs and be hidden on a shared screen. The core holds no business features (spec §5, principle 1): it cannot read a plugin's file, and polling a plugin's tool from the core would put a schedule of its own on every source. A connected server online pushes nothing, so it is the one source the core reads, and only when the user lets its tool run unasked.

## Decision

1. A plugin pushes its nearest item with a notification, `notifications/jarvis/upcoming` (`{ next: { atMs, title } | null }`, unknown fields refused), relayed like a notice and accepted only with the `notify` permission.
2. The core keeps one value per plugin that runs and publishes `upcoming.changed { next }`, the nearest of them, only when it changes; `status` carries it. A plugin that starts again, fails or is turned off loses its value.
3. A title past 300 characters is cut, never refused: a long title must not leave an older one on screen. A time past the latest a date holds (8.64e15 ms, <https://tc39.es/ecma262/#sec-time-values-and-time-range>) counts as nothing to come.
4. The sender repeats its value: the relay drops a notification when its queue is full. The reminders plugin sends it at each turn of its scheduler, which sleeps a minute at most, with or without a reminder to come. Order is not kept either: the client hands each notification to a task of its own, so two sent together may arrive reversed until the next repeat.
5. The line is hidden by `DisplaySettings.hideUpcoming`, shown by default. The setting changes what the HUD shows, pauses background calendar reads while hidden, and grants no right.
6. `upcoming.changed` is in the widgets' `conversation` scope, the narrowest one that fits: the title is the user's text.
7. A connected server that offers a next-event read (`McpSession::next_event_request`, Google Agenda's `list_events` with `{ "orderBy": "startTime" }`) is read in the background outside any turn by `UpcomingWatch` only when `hideUpcoming` is false and `PlanGate::unasked` accepts the call: a whole-tool `allow` rule (« Toujours ») with no validation needed. Default (« Demander »), explicit « Demander », « Jamais », an argument-only `allow` rule, or an unknown/unregistered tool neither reads nor opens a card. Permission, connection and visibility are verified again before publishing; withdrawing the right or disconnecting removes the shown event at once. Only timed, titled, future events within 7 days that are neither cancelled nor declined by the user are kept; errors, unreadable answers and approval prompts return nothing. Reads run on connect, after any other tool of the source succeeds (the core does not know which ones write), on unmasking, permission grant, event start, bus lag and otherwise every 5 minutes (bounded to 30 s). An event that starts while a read is under way leaves the line at once and is followed by another read.

## Consequences

- Built-in plugins push via `notifications/jarvis/upcoming`; online calendars (Google Agenda, JAR-633) plug a reader into `jarvis-plugins` and feed the same `Upcoming` board in the core without adding calendar business logic to the core.
- Google Agenda shows nothing by default until the user sets `list_events` to « Toujours » in « Fonctions »; the display switch reminds them and grants no right.
- A plugin without the `notify` permission cannot show a line.
- A change reaches the screen at once; a lost reminder within a minute, a remote calendar change within 5 minutes.
- The protocol version rose in JAR-543; JAR-633 adds no wire change.

## Sources

- MCP notifications: <https://modelcontextprotocol.io/specification/2025-06-18/basic#notifications>
- Google Workspace Calendar MCP `list_events`: <https://developers.google.com/workspace/calendar/api/v3/reference/mcp/tools_list/list_events>
