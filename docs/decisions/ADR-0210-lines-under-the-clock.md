# ADR-0210: The lines under the clock are declared and pushed by each source

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-824
- Supersedes: the display under the date of [ADR-0151](ADR-0151-upcoming-item-pushed-by-plugins.md) and [ADR-0185](ADR-0185-weather-pushed-by-a-plugin.md)
- Amends: [ADR-0136](ADR-0136-display-settings.md) (display settings)

## Context

The weather and the next reminder or calendar event each had their own message, protocol type, event, board and HUD component. Adding a source that shows a line under the clock meant touching the core, the protocol and the screen for every such datum. The validated HUD shows generic lines under the clock, at most three, in the order of the settings, each with an optional marker, a short text, an optional end time and an optional click.

The core holds no business features (spec §5, principle 1): it may keep and publish a bounded typed value a plugin pushes without knowing what feature it comes from. A connected server has no manifest: its connector declares whether it offers a line. A line's text comes from outside and may be a user's reminder or a calendar title: it is only shown, never logged or read as an instruction. A source hidden in the settings must not be read online.

## Decision

1. **A plugin declares its line in its manifest**: `[home] line = true` requires the `notify` permission, and optional `[home.credit]` carries `{ text, url }` whose text is a non-blank `Localized` and whose `url` is `https` with a host and no credentials. A manifest with a line needs `notify` (`ManifestError::LineWithoutNotify`); a bad credit is refused (`BadCreditUrl`, `EmptyCreditText`). A plugin whose tokens it only gets at a call (`[[accounts]]`, JAR-875) instead declares `[home] read = { tool, arguments }`: the core reads that tool through `HomeWatch` under the whole-tool « Toujours » rule, as for a connected source; the plugin never pushes that line. Unknown fields are refused.
2. **A plugin pushes its line** with `notifications/jarvis/home_line` (`PluginHomeLine { line: HomeLine | null }`) under `notify`: `HomeLine { lead, text, untilMs, open }`, where `lead`, `untilMs` and `open` are optional and `text` is `Localized`. `open` is `window` (the function's window from `[front.window]`) or `credit` (its `[home.credit]` link), both declared in the manifest, never a URL in the message. `line: null` removes the line.
3. **The core keeps one line per source** in `HomeBoard` (`crates/jarvis-core/src/home/`), in settings order, under one lock while a change is published so `home.changed { lines }` keeps its order. A line's text and marker are cut at 300 characters (`HOME_LINE_TEXT_CHARS`), never refused; an `untilMs` past the latest date (8.64e15 ms, <https://tc39.es/ecma262/#sec-time-values-and-time-range>) drops the line; an `open` not declared by the source drops the line. The text is never logged nor read as an instruction. A source that starts again, fails, is disabled or stops loses its line. `status` carries the same lines (`CoreStatus.home`). `Event::HomeChanged` carries the user's text and stays in the `conversation` scope, the narrowest that fits, as the two events it replaces were (the widget filter that read the scope was removed with the widget surface).
4. **A connected source has no manifest**: `McpConnector::home_line` says whether its server offers a line, and `ConnectionInfo.home` names the source (`mcp:<id>`) the HUD lists. Its connector's session exposes a `HomeLineSource` (`McpSession::home_line_source`) that asks a tool and builds the `HomeLine`; `HomeWatch` reads it outside any turn only while the source is not hidden and `PlanGate::unasked` accepts the call (a whole-tool `allow` rule, « Toujours », with no validation needed). Default (« Demander »), « Demander », « Jamais », an argument-only rule or an unknown tool neither reads nor opens a card. Permission, connection and visibility are verified again before publishing; withdrawing a right, disconnecting or hiding removes the shown line at once. Reads run on connect, after another tool of the source succeeds, on unmasking, permission grant, when the shown line ends, after a bus lag, and otherwise every 5 minutes; each is bounded to 30 s. The Google calendar line is the event's local time (hour today, day and hour otherwise), its title as text, its start as `untilMs`, with no click; `jarvis.google` reads it through `[home] read` (JAR-728). A hidden plugin keeps its line in the core and the HUD hides it; a hidden connected source is cleared and not read online.
5. **The screen shows at most three lines** (`HomeLines.svelte`, order of the core, which is the settings' order), skipping hidden sources and lines past `untilMs`. A line with `open = window` is a button opening its function's window; `open = credit` is an `https` link from the manifest carrying the licence credit. A line past its end disappears without an event from the core. The minimal view hides all lines. The weather line opens Open-Meteo by its declared credit, and « Confidentialité », « Données utilisées » cites each function's credit text and link from its manifest.
6. **The settings choose sources**: « Affichage », « Lignes sous l'heure » has one switch per source, from the manifests' `[home] line = true` or `[home] read` and the connection list's `home` sources, stored as `DisplaySettings.hiddenHomeLines` (`Vec<PluginId>`). A file from before has `hideUpcoming`: `true` hides `jarvis.reminders` and every recorded connection (`mcp:<id>`), `false` hides nothing; the rest of the file is unchanged. The setting grants no right.
7. **Weather, reminders and the connected calendar use only this mechanism**: reminders push the first reminder (its moment as marker, its text, its ring as `untilMs`, `open = window`); weather pushes the reading (its read time as marker, `temperature °C, sky · place` in each language, `readAt + 60 minutes` as `untilMs`, `open = credit` with the Open-Meteo CC BY 4.0 credit in its manifest); the calendar line is read by `HomeWatch`, through a connection's `HomeLineSource` or `jarvis.google`'s `[home] read` for `list_events` (JAR-728). The old `upcoming.changed`, `weather.changed`, their types, messages, boards and HUD components are removed; the protocol version rises to 100.
8. **A test plugin shows its line without touching the core**: a manifest with `[home] line = true` and `notify` and a `home_line` push is enough; `jarvis-core`'s integration test adds such a plugin to the harness and sees its line.

## Consequences

- A new source of a line is a plugin manifest, a `home_line` notification or a `home` read and nothing in the core or the HUD; a connected source adds `home_line` and a `HomeLineSource` to its connector. A new line appears in « Lignes sous l'heure » without a list to edit.
- Weather, reminders and the calendar show together, each with one line, at most three reach the screen; the weather's licence link is its click and « Données utilisées » in privacy.
- A hidden source's line stays in the core for a plugin and comes back when shown; a hidden connected source is not read online, as `hideUpcoming` used to do.
- An old `config.toml` opens; a hidden next reminder stays hidden, and its recorded connections stay unread.
- Hiding no longer grants a permission, and the protocol is not compatible with version 99.

## Rejected

- **One type, event and board per datum**: every new source would touch the core, the protocol and the screen (the reason for this ADR).
- **A URL in the message**: the message comes from outside the core and a link must be declared and checked as `https` in the manifest.
- **A single switch hiding everything**: the user chooses by source, and a hidden calendar must not be read online.
- **Keeping `hideUpcoming` beside the list**: two settings would say the same thing and disagree.

## Sources

- JAR-824; project note « Conception — 18 · Refonte du HUD », decision 5 and « Transactions and concurrency ».
- [ADR-0151](ADR-0151-upcoming-item-pushed-by-plugins.md), [ADR-0185](ADR-0185-weather-pushed-by-a-plugin.md), [ADR-0136](ADR-0136-display-settings.md).
- [Open-Meteo licence](https://open-meteo.com/en/licence): CC BY 4.0, a link next to the data; GeoNames credited.
