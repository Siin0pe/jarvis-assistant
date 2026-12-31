# ADR-0197: The name heard is enough to call Jarvis

- Status: Accepted; the second pass's rule of point 2 superseded by [ADR-0211](ADR-0211-second-pass-text-replaces-the-stream-s.md)
- Date: 2026-12-30
- Ticket: JAR-795
- Supersedes: [ADR-0172](ADR-0172-call-rule-by-punctuation.md), the call rule of point 2 of [ADR-0080](ADR-0080-wake-by-transcript.md) and of point 4 of [ADR-0174](ADR-0174-remove-half-heard-name-lists.md)
- Amends: points 4 and 6 of [ADR-0043](ADR-0043-listening-thread-recognizer-and-barge-in.md)

## Context

`Addressing` decided whether a transcript that names Jarvis calls him or speaks of him, by the punctuation around the name and a list of about sixty interjections, refused a sentence past 200 or 400 characters, and rewrote the request around the name. A request the recognizer punctuated otherwise (« Jarvis quelle heure est-il ») was dropped without a word. The maintainer decided on 30 December to remove these rules, with no replacement and no measure.

## Decision

1. **A transcript that says a spelling of the name wakes Jarvis**, wherever it stands and however long the text (`names_jarvis`). The spellings are unchanged (`jarvis_protocol::spoken_name`).
2. **The request is the whole transcript**, the name included, « Jarvis » said alone too. With a second recognition pass, its text is the request when it says the name, the stream's otherwise.
3. **The interjection lists, the punctuation rule, the length limits and the rewriting are removed.** No model request judges the sentence instead.
4. **Without the name, nothing heard at rest is written or sent** (EF-25, ENF-10). The echo filter still runs first: Jarvis saying his name never wakes him.
5. **No stored data changes.**

## Consequences

- Speaking of Jarvis without speaking to him wakes him, which EF-25 refused.
- A name said alone costs a turn. What is said while that turn runs is judged by the short intent request ([ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md)).
- In a conversation, a mention is a wake: it opens the window again and closes the last request, so its rest is no longer joined to it.
- Over an open card, the name alone calls Jarvis back to it: the card stays and waits for its answer.
- A direct command after a greeting (« Hey Jarvis, merci ») goes to the model at rest, as in a conversation.
- The memory takes the name out of the words it searches past requests by, and keeps no request that is the name alone.
- « Stop » cuts at rest only when it opens the text, the name alone before it (« stop », « Jarvis, stop »), as in a conversation: « Hey Jarvis, stop » goes to the model.
- The bench's traps that say the name count as such (`TrapKind::CallInWords`).
- Not measured: wakes and false wakes.

## Sources

- JAR-795 and the design note of its project, decision 4.
- `crates/jarvis-voice/src/wake.rs`, `crates/jarvis-voice/src/service/hearing.rs`, `crates/jarvis-voice/tests/it/wake_name.rs`.
