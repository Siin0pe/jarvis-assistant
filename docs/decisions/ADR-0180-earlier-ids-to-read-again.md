# ADR-0180: The ids an online account gave earlier serve to read again, never to change

- Status: Proposed; points 2 and 3 amended for built-in plugins by [ADR-0184](ADR-0184-earlier-plugin-ids-confirmed-on-card.md)
- Date: 2026-12-29
- Ticket: JAR-768
- Amends: [ADR-0112](ADR-0112-ids-come-from-a-tool.md), point 3

## Context

« Lis mes trois derniers mails », then « ouvre le deuxième »: the second request needs the id of a mail listed in the first, and ADR-0112 gives a past call back as « Done. » alone. In the dev app with a real Gmail account, the mail was opened once in three tries: the model made an id up, was refused, and rarely listed again. The answer it reads still says which mail is the second.

## Decision

1. **A past result of an online account keeps its ids.** When it is JSON, its `id` values are given again with the objects and lists that lead to them, in the server's order, and nothing else (`agent/earlier_ids.rs`). A value that is not letters, digits, `-` and `_` is dropped: no sentence of a server passes as an id. Past `MAX_ARGUMENTS`, none is given.
2. **They serve a lookup only.** `PlanGate::looks_up` says a call reads: a plugin's tool that changes nothing, or a lookup Jarvis knows of a catalogue server. A call that changes something still needs an id read in its own request, as ADR-0112 says.
3. **The plugins' results are unchanged**: the tools of theirs that take an id change something.

## Consequences

- Opening an object listed before takes one step less. If it is gone, the server says so.
- Up to 1,000 bytes more for each past call of an online account.

## Considered and rejected

- Giving the titles beside the ids: their key differs for each server, and the answer already says them.
- Allowing these ids for a change: the list may be out of date, and the wrong object would be changed.

## Sources

- [ADR-0112](ADR-0112-ids-come-from-a-tool.md), [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md).
- Google, Gmail API, `users.messages` and `users.threads` (`id`): <https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages>.
