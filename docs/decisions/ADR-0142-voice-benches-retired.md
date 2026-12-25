# ADR-0142: The voice benches whose choice is made are removed

- Status: Accepted
- Date: 2026-12-24
- Tickets: JAR-607

## Context

`jarvis-bench` held the benches that chose the voice's models. [ADR-0033](ADR-0033-silero-vad-v6.md) chose Silero VAD v6.3 and said its bench, `jarvis-bench vad`, stays to re-measure a new release or other settings. The other choices are made too: the wake is by transcript ([ADR-0080](ADR-0080-wake-by-transcript.md)), and the voice is Kyutai's Pocket TTS ([ADR-0042](ADR-0042-pocket-tts-voices.md)). Code kept for a measure nobody runs is still compiled, linted and reviewed.

## Decision

- `jarvis-bench vad` is removed. This supersedes that line of ADR-0033; the rest of ADR-0033 stands.
- The other benches of a decision already made go with it: the voice chain prototype (`chain`), Parakeet and Canary in a sliding window (`stt --engine`), and the sherpa-onnx voices (`tts --engine`). The last one also supersedes the line of [ADR-0035](ADR-0035-speech-engine-voices-and-priority.md) that kept the bench's sherpa adapter.
- The models only those benches read leave `models.lock`.
- The results and their reasons stay in [research/](../research/) and the ADRs.

## Consequences

A new Silero release, or another model to compare, is measured by taking the bench back from git: commit `0ef0d8d7` is the last with all of them.
