# ADR-0245: Listening and conversation

## Decision

Jarvis wakes when a transcript says its name, and the whole sentence is the request. A bad transcription is fixed in the recognizer, never by a list of sounds. After an answer, speech is a request without the name, three in a row at most. « Stop » said over Jarvis cuts it; another sentence heard while it thinks or speaks is judged by a short request to the model: stop, pause, nothing or a new request. A pause silences Jarvis at once; the answer under way goes on in writing. Each sentence is its own request. The conversation closes after five minutes.

## Why

The name and a few exact words work when the model does not; everything else needs understanding.

## Safeguards

- Nothing heard at rest without the name is written or sent.
- The model cannot reopen a microphone you cut.
- A yes that may be Jarvis's own echo accepts nothing.
- Jarvis saying its name never wakes it.
- The logs hold marks of a decision, never the words.
