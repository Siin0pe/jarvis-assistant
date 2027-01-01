# ADR-0112: An identifier the model passes comes from a tool result of the turn

- Status: Accepted; confirmed by [ADR-0159](ADR-0159-no-ceiling-on-listening-delays.md) (JAR-615 point 24); point 3 amended by [ADR-0180](ADR-0180-earlier-ids-to-read-again.md) and [ADR-0184](ADR-0184-earlier-plugin-ids-confirmed-on-card.md); the single new try of point 2 superseded by [ADR-0232](ADR-0232-a-malformed-call-is-answered-like-any-other.md)
- Date: 2026-12-17
- Ticket: JAR-428

## Context

In a test of beta 6, asked to end the session, Qwen3.5-9B answered that it could not, and called `reminders.cancel` with `{"id": "r1"}` in the same answer. No tool had given that id: the model made it up. The call ran with no card, since `reminders.cancel` had no reason to confirm and so defaulted to « Toujours » ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)); it failed only because no reminder had the id `r1`. With an id that existed, a reminder of the user would have gone.

A tool that changes or removes an object by its id (cancel a reminder, mark it done, postpone it, change it) acts on what the id names. An id is never something the user says: the model reads it in the result of a listing. An id the model writes without such a result is a guess.

## Decision

1. **A manifest names the arguments that are identifiers**: a tool's `ids` lists JSON pointers, as `paths` does (`ids = ["/id"]`), validated as pointers (`ManifestError::BadPointer`). `reminders.update`, `reminders.done`, `reminders.snooze` and `reminders.cancel` declare `/id`.
2. **The agent loop runs a model's call only when each of those values appeared in a tool result of the turn** (`agent::tool_ids::checked`, asked through `PlanGate::ids`). The value must be a whole word of a `ChatMessage::Tool` text: no letter, digit, `-` or `_` around it, so `r1` is not found in `r12`, nor `1` in a date. A call that fails is not run, with the answer's other calls, as a malformed call is: the model reads « the id "r1" of reminders.cancel is in no tool result of this request: call the tool that lists them first, then use an id it gave », and tries again once (spec §6.2). An argument left out is the tool's to refuse.
3. **Only this turn's results count.** Past turns reach the model as their request and answer text only ([prompt](../../crates/jarvis-core/src/agent/prompt.rs)): an id said there was not read from a tool of this request, so the model lists again, one more step.
4. **A window's action is not checked**: `tool.run` runs the id its plugin's own page holds, with no model (`agent/run/action.rs`).
5. **A deletion of data that is not a file asks first**: `PermissionReason::DeleteData`, beside `DeleteFile`. It stays on the computer (a spoken « oui » can answer it, [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md)), defaults to « Demander », and the user may set it to « Toujours » in « Fonctions », where the tool shows as one that deletes. `reminders.cancel` and `mail_templates.remove` declare it.
6. **The card names the object** (JAR-496): « Annuler un rappel : « boire de l'eau » ». A plugin names the objects of a successful result in `_meta["jarvis/names"]`, an object `{ id: name }`, read into `ToolResult.names`, cleaned and kept for the turn under its plugin and id; the result leaves the core without it, so neither the HUD nor the history holds it (`agent::tool_ids::Names`, `permissions/named_card.rs`). The name is never the model's words: a result that gives none names nothing, a name of another plugin names nothing, and two names that differ leave the card with the tool's summary alone.

## Consequences

- A made-up id never reaches the plugin; a cancel the model asks shows a card even with a real id.
- Cancelling « le rendez-vous » takes a listing then the cancel, in one turn; the second step was already what the model did when it had no id.
- The check reads the text of the results, not the plugin's data: an id that appears in a result for another reason (a number in a reminder's text) passes it. The card's name comes from the plugin's typed names, and the plugin's own refusal of an unknown id stays behind the check.

## Sources

- [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md) (the permission gate), [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md) (each tool's permission), [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md) (a spoken « oui »).
- Project specification §6.2 (one new try after a malformed call).
