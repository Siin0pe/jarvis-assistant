# ADR-0193: Remove follow-up journal cues and account-relinking verbs

- Status: Proposed; the last sentence of point 1 superseded by [ADR-0209](ADR-0209-no-word-rule-for-a-request-asked-again.md)
- Date: 2026-12-29
- Ticket: JAR-717
- Amends: point 4 of [ADR-0097](ADR-0097-follow-up-hears-every-reply.md), point 8 of [ADR-0134](ADR-0134-account-linked-for-a-request.md), and point 4 of [ADR-0171](ADR-0171-remove-keyword-guesses.md)

## Context

[ADR-0171](ADR-0171-remove-keyword-guesses.md) removed the keyword guesses for live figures, calculations and hidden opening sentences (JAR-717), leaving two remaining word lists whose files sat in open pull requests at the time:

1. **Follow-up window journal cues** (`listen/follow_up.rs`, `listen/follow_up/lexicon/{fr,en}.rs`, [ADR-0097](ADR-0097-follow-up-hears-every-reply.md) point 4): `Cue` and `speaks_to_jarvis` checked pronouns, polite forms, fillers, imperatives, short reply length and exchange word overlap only to log a cue that nothing acted on.
2. **Account-relinking verbs** (`agent/run/declined.rs`, `agent/run/declined/{fr,en}.rs`, [ADR-0134](ADR-0134-account-linked-for-a-request.md) point 8): `asks_to_link` scanned a request for French and English verbs to lift a previous « Pas maintenant » on `connections.link`.

Both pull requests are now merged, so the cleanup decided on 28 December 2026 can be completed.

## Decision

1. **Remove the follow-up journal cues.** `Cue`, `speaks_to_jarvis`, and the `YOU`, `ASKS_YOU`, `PLEASE`, `FILLERS` and `IMPERATIVES` lists in `listen/follow_up/lexicon/{fr,en}.rs` are removed. `FollowUp` becomes `Command`, `Reply`, `Flow` and `Empty`, and `FollowUp::read` keeps only the flow length bound (`FLOW_CHARS`, 200 characters) and the empty/hesitation-sound check (`SOUNDS`). `Exchange::taken_up_by` (`STEM_CHARS` and `COMMON`) stays for `agent/prompt/asked_again.rs`, which also owns `REPLY_WORDS` (4 words) for short follow-ups.
2. **Remove the verbs that lift « Pas maintenant ».** `asks_to_link` and `agent/run/declined/{fr,en}.rs` are removed. « Pas maintenant » (`declined_now`, `declined_before`) holds for the rest of the conversation; the model's tool result tells it the user can link the account from « Fonctions » or in a new conversation.

## Consequences

- The listening journal logs `FollowUp` (`Command`, `Reply`, `Flow`, `Empty`) with word and character counts, without reply cues.
- After « Pas maintenant », asking Jarvis in words in the same conversation no longer reopens the account-linking card: the user links the account through the button in « Fonctions » or in a new conversation.
- One fewer per-language word-list module to maintain when adding a language (`docs/add-a-language.md`), and a smaller lexicon in `listen/follow_up/lexicon/`.

## Sources

- JAR-717.
- [ADR-0097](ADR-0097-follow-up-hears-every-reply.md), [ADR-0134](ADR-0134-account-linked-for-a-request.md), [ADR-0171](ADR-0171-remove-keyword-guesses.md).
