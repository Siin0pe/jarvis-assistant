# ADR-0156: A spoken « oui » answers a card only when the voice says its whole announcement

- Status: Proposed; a card that teaches a procedure takes its « oui » on screen only ([ADR-0183](ADR-0183-spoken-procedures-in-memory.md)); the typed « oui » of point 2 superseded by [ADR-0219](ADR-0219-only-stop-yes-and-no-act-without-the-model.md)
- Date: 2026-12-26
- Ticket: JAR-646
- Supersedes: point 1 of [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), « without untrusted sources, it is true »

## Context

A card's announcement quotes the values of its steps: a text, a recipient, a file's name. The voice says it through the Markdown filter (`SpeechFilter`), which leaves out HTML, images, addresses, link targets, ids and marks, and says nothing of a sentence that names a tool with no label. Nothing told the user, and a « oui » said aloud accepted the action: they approved a value they had not heard whole.

## Decision

1. **What the voice gets is compared with the announcement**: unless both hold the same characters in the same order, spaces aside, `PermissionRequest::spoken_yes` is false (`said_whole`), with or without untrusted sources, voice on or off. No list of what the filter removes is kept, so a new removal is seen with no change.
2. **The card closes the spoken « oui » as it opens**: a « oui » said or typed gets « Confirme celle-là à l'écran. », and the card's buttons (`permission.decide`) still accept; `jarvis-cli`, which only submits text, is refused like the voice. A « non » is always taken.
3. **Jarvis says why**: the filtered question, then « Une partie n'est pas lue : réponds à l'écran. », or that sentence alone when nothing of the question is left. The announcement itself is unchanged, and the wait notices do not take the sentence.
4. Points 2 to 7 of ADR-0106 hold.

## Consequences

- A loss that changes nothing to the meaning closes the spoken « oui » too: `*.txt`, `\.`, an emoji.
- The model's answer is read as before.
- Not covered: an announcement past 200 characters is said by the names of its steps and compared in that form, so its values are still not said before a spoken « oui » (ADR-0106, point 3).
- Not covered: what the speech engine does with the text it gets.
- Not measured: how often a usual announcement closes the spoken « oui ». Not heard with a real voice.
