# ADR-0228: The answer is what the model wrote, and the voice says every sentence of it

- Status: Proposed; supersedes point 2 of [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md) (no model text before or between tool calls) and « each tool by its label » in point 4 of [ADR-0016](ADR-0016-orchestrator-and-event-bus.md)
- Date: 2026-12-31
- Ticket: JAR-881

## Context

The core changed the model's answer: it wrote a tool's label in place of its name, dropped the text written after a tool and ahead of another call, hid what the model said after « Pas maintenant » on an account card, and the voice skipped sentences, ids and web addresses without a word.

## Decision

1. **The text shown, kept in the history and read back by the model is the model's.** No tool's name is replaced.
2. **Text written before a tool call goes out**, between two tools too, as it comes.
3. **The voice says every sentence of the answer.** It removes only the formatting: the Markdown marks, a link's target, images, HTML, code blocks and pictograms. A name, an id, an address and a call written as text are said.
4. **After « Pas maintenant » the model's answer is shown and said**, as after a rule's refusal. No second try is asked then.
5. A step that waits for something still holds its text until it ends: the first try of an awaited tool ([ADR-0155](ADR-0155-answer-awaited-by-a-plugin.md), an answer without the call stays unsaid), its second try, and a step whose text a plugin's words replace ([ADR-0166](ADR-0166-answer-written-by-a-plugin.md)). When such a step calls a tool, its text goes out.
6. A card's question goes through the same filter, so a question holding a bare address, an id or a tool's name is now said whole and takes a spoken « oui » ([ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md)). The card and its other limits are unchanged.

Nothing replaces what is removed: no new tool, model or request, and no measure.

## Consequences

- A technical name or an id may be read aloud.
- The model may announce a step and then not do it, or insist after « Pas maintenant »: the receipt says what was done.
- The core no longer needs `linkify`.

## Sources

- JAR-881; the audit of 29/12, points R1a, R1b, R15, R17 and L2b (L2b is held by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)).
