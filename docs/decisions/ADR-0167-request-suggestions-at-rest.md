# ADR-0167: Request suggestions on the full screen at rest

- Status: Proposed
- Date: 2026-12-27
- Ticket: JAR-544, amended by JAR-726

## Context

The full screen at rest shows only the last request and answer, and a new user does not know what Jarvis can be asked. The suggestions must only offer what works now: a function that is on, an account that is connected, and no tool set to « Jamais ». A list of user habits would read personal data, and a second list of plugins in the HUD would drift from the manifests.

## Decision

1. **A tool declares its phrase in the manifest.** `ToolPolicy.suggestion` is an optional `Localized` (`en`, `fr`), 1 to 32 characters in each language (`SUGGESTION_MAX_CHARS`), with no control, invisible (`is_invisible`, bidi marks included) or line-separator character; any such phrase, or a blank or longer one, refuses the manifest (`ManifestError::BadSuggestion`). `reminders.list`, `system.time`, `websearch.search` and `notes.list` declare one on their read-only tool, and each published manifest raises its `version`.
2. **A connected account's phrase comes from the catalogue.** An entry of the known services (`KnownSuggestion`: a tool, `en`, `fr`, under the same limit) names it, and the core puts it on that tool of the server at the entry's address (`ConnectionTool.suggestion`). Google Agenda (`list_events`) and Gmail (`search_threads`) have one. A server outside the catalogue has none, whatever its tools are named; the HUD names no tool.
3. **Only what is feasible.** A plugin suggestion needs its plugin on (running, starting or restarting, never disabled or failed) and its tool not set to « Jamais »; an account suggestion needs the connection connected, the server listing the tool, and the tool not set to « Jamais ». When `permission.settings` cannot be read, no suggestion is shown.
4. **Three at most.** Connected accounts come first, in the order of `connection.list`, once per tool, then one tool per plugin in the core's order; the phrases follow the settings' language, and none is truncated: the text sent with `turn.submit` is the visible text.
5. **At rest or paused, not during an answer.** The row sits under the last answer, which stays shown; it is hidden while a turn runs, waits, speaks or listens, in the minimal view, and while the model cannot answer. The screen reads `connection.list` and `permission.settings` when it opens, as it already reads `plugin.list`; the plugin states follow the store.
6. **Keyboard and sending.** Each suggestion is a button; a click or Enter sends its visible phrase through `turn.submit` as typed text. Buttons are marked `aria-disabled` while sending, a refusal is shown under the row, where it covers no line of the answer, the focus returns to the screen's heading when a row holding it disappears, and Space on a button does not hold push to talk.
7. **Protocol version 75.** `ToolPolicy.suggestion` is added to `jarvis-protocol` with no stored-data migration; `SUGGESTION_MAX_CHARS` and the 3-suggestion bound are proposed in `docs/rules/numbers.md`.
8. **Protocol version 94.** `ConnectionTool.suggestion` is added, with `PermissionRequest.links` for the approval card (ADR-0134), with no stored-data migration.

## Consequences

- The full screen tells the user what works now without a table of plugins in the HUD or reading the user's history.
- A plugin or account set to « Jamais » disappears from the suggestions; a manifest with a phrase over 32 characters is refused.
- A new suggestion for a plugin is a line in its manifest, and for an account a phrase in the known services of `jarvis-plugins`.
- The row occupies the chips' height (32 px at 1440 × 900) already reserved under the answer by `stage.ts`, so three 32-character buttons fit the 840 px of the bottom without covering the longest answer or the footer.

## Rejected

- **User habits**: they read personal data and would offer what a function used to do.
- **A table of plugins in the HUD**: a second list naming plugins would drift from `plugin.list`.
- **A core command that computes the suggestions**: the three reads (`plugin.list`, `connection.list`, `permission.settings`) already exist.
