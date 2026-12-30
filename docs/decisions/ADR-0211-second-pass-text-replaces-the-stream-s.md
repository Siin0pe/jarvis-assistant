# ADR-0211: The second pass's text replaces the stream's, whatever its words

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-827
- Amends: point 4 of [ADR-0100](ADR-0100-recognition-model-choice-and-second-pass.md) and point 2 of [ADR-0197](ADR-0197-the-name-heard-is-enough.md)

## Context

With the medium and heavy recognition models, rules on the text decided whether the more accurate transcription was used: the stream's text had to hold 3 words or more, and at rest the second text had to say the name again.

## Decision

Those rules are removed, with no replacement. A second transcription with a word in it replaces the stream's, for a short answer as for a sentence, and at rest once the stream's text has said the name.

The stream's text still stands, with no wait, for a text that is nothing but « stop » and the name, for an utterance longer than 8 s and for one that began on Jarvis's echo or had his words taken out. It also stands when the second pass hears no word. The core's rules for a stop and for the answer to a card do not change.

## Consequences

- A second transcription that is worse than the first is no longer set aside.
- A short answer waits for the second pass, and a card reads its text: a model that writes « oui » in another language or another way leaves the card unanswered, and one that writes « oui » for another word answers it.
- The second text does not go through the echo filter: what is left of Jarvis's voice in the audio may be written beside a short answer, which then answers no card.
- « Stop » said with a hesitation (« euh, stop ») is transcribed again like any request: it stops only if the second text still holds the stop.
- The name said alone is transcribed again too: written as another word, it is a request, and an open card does not stay.
- Nothing was measured, on the developer's decision.

## Sources

- JAR-827.
