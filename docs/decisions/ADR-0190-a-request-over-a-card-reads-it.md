# ADR-0190: A request said over an open card reads what the card asked

- Status: Proposed; extends point 3 of [ADR-0157](ADR-0157-card-answered-by-voice.md); point 1 amended by [ADR-0213](ADR-0213-card-answered-by-exact-yes-or-no.md), point 4 by [ADR-0221](ADR-0221-context-sent-in-the-users-message.md); point 5 superseded by [ADR-0224](ADR-0224-a-sentence-is-never-joined-to-the-last.md)
- Date: 2026-12-29
- Ticket: JAR-658

## Context

Over an open card, any words that are not an answer to it are a new request: it ends the turn and closes the card, with nothing run (ADR-0157, point 3). « oui mais change l'heure » is one. The model could not act on it: the calls a card asks for never ran, so no history holds them.

## Decision

1. **The words are not told apart.** Which words answer a card is unchanged, and no list of phrases nor pattern is added to read a reserve or another way to refuse.
2. **The model reads what the card asked**, beside that request only: the name and arguments of each call that needed a yes, and that none ran (`card_left`). A call it makes again is reviewed as any other and asks on a card of its own.
3. **Nothing is given of a plan that follows text from outside** ([ADR-0030](ADR-0030-untrusted-sources-on-the-card.md)): a step that asked only for that reason would run without a card in a turn that read none of it.
4. **A call's arguments are left out** past 1,000 bytes of JSON in all, or when they hold an « @ »: an address read in this context counts as given by the user (`agent/given/people.rs`), and the guard never checked those of a body.
5. **A request joined to the previous one** (ADR-0133) reads what that one read: the end of a request said as its card opened reads no card, and a change said in two parts still reads it.

## Consequences

- « oui mais change… » and « ne la lance pas » close the card; the model answers them.
- After text from outside, the model knows nothing more of the card than before this decision.
- A call made again that names an online account's id or a server found by search may be refused until the model lists or searches again: those guards read the turn, not this context.

## Rejected

- **Leaving the card open on « oui, mais… »**: it needs a list of the ways to hold back, in each language, which never ends.
