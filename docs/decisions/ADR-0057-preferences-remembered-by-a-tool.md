# ADR-0057: The model keeps a preference with a tool, asked after text from outside

- Status: Proposed (built in JAR-177; the choice between the tool and a model call at the close is open); « follows the validation mode » (point 3) superseded by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md): it follows its permission; amended by [ADR-0183](ADR-0183-spoken-procedures-in-memory.md): the tool also keeps procedures, recalled ahead of preferences
- Date: 2026-12-08
- Tickets: JAR-177

## Context

The memory kept only requests ([ADR-0115](ADR-0115-long-term-memory.md)). Preferences need the model: either a second call when a conversation closes, or a tool the model calls during the turn. A memory is read again in later conversations, so text from outside that reaches it lasts beyond the turn that read it. [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md) only warns on a card that is asked anyway.

## Decision

1. The core tool `memory.remember` takes one bounded text, kept as a preference. No second model call at the close.
2. After a read of text from outside in the same turn, it asks a card in every validation mode, whatever a rule allows, with no « toujours ». This is an exception to ADR-0030, point 3.
3. Otherwise it follows the validation mode like any step that writes, and a notice says what was kept and where to forget it.

## Consequences

- No extra model call at the close, which the i5 could not afford quickly.
- Provenance stays per turn: an earlier answer that repeats outside text is in the history, and a later turn that calls the tool asks no card. The notice and the memory screen are what is left to the user then.
- Preferences are recalled at every turn, before the requests, within the same bound of four items (`RECALL_K`), under a heading that tells the model not to act on them (JAR-501): « comment je m'appelle ? » shares no word with « l'utilisateur veut être appelé Alex ». With more than four, the ones sharing a word with the request go first, then the newest, and no past request is recalled.
- A preference is written about the user in the third person. Read back as « je veux être appelé Alex », the model took it for itself in 4 of 160 answers (« je m'appelle Alex »), against 0 of 160 in the third person.

## Sources

- [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md), [ADR-0115](ADR-0115-long-term-memory.md).
