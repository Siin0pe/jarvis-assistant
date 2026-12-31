# ADR-0216: Phrases about the last answer go to the model

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-731
- Supersedes: point 5 of [ADR-0101](ADR-0101-model-pauses-and-stops-itself.md)

## Context

Lists of exact phrases let the core answer before the model: « répète » said the last answer again, « plus court » added a fixed instruction to a turn, and « es-tu là » was answered « Oui, je suis là. ». The developer decided on 28 December to keep no such special case, and on 30 December to remove without a replacement or a measure.

## Decision

1. **« répète », « plus court » and « es-tu là », with their English forms, are requests**, said or typed. The model reads them with the conversation, its last answer included.
2. **Their lists and what served only them are removed**: `DirectCommand::Repeat`, `Shorter` and `Presence`, the shortening instruction and the three ready-made phrases.
3. **« stop », « oui » and « non » are unchanged.**

## Consequences

- « répète » and « plus court » go through the model, so they are slower, and « répète » is no longer word for word. With no model ready, they get the answer any request gets.
- As any request, one of them said over a running turn can end it, and one said over an open card closes it with nothing run ([ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md)).
- They are no longer direct commands, so long-term memory may keep them as requests ([ADR-0115](ADR-0115-long-term-memory.md)).

## Sources

- JAR-731; audit of 29 December 2026, L3a.
