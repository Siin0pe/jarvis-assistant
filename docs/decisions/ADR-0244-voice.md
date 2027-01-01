# ADR-0244: Voice

## Decision

Everything is local. Nemotron transcribes as you speak, in the language of the settings; a second model may read the request again, and its text then replaces the first. Pocket TTS speaks, one voice per language, and says every sentence of the answer. AEC3 removes the echo. The end of a sentence is decided by silence alone. If the voice fails, Jarvis works with the keyboard. The voice threads run above other programs.

## Why

A voice assistant that sends audio away, or that waits behind other programs, is not usable.

## Safeguards

- No audio or transcript leaves the computer.
- Never the voice of another language.
- A failed voice part stays off and says so; it never blocks typing.
- Vendored voice code stays as its authors wrote it, each change marked.
- Pocket TTS needs the vendored `ptts` at 0.4.0-rc.3: the one pre-release allowed.
