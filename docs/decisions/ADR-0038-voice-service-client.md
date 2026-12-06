# ADR-0038: The voice service behind `VoiceLink`, started beside the model

- Status: Proposed; point 6 superseded by [ADR-0043](ADR-0043-listening-thread-recognizer-and-barge-in.md)
- Date: 2026-12-06
- Ticket: JAR-110 (parent JAR-16)
- Supersedes: in [ADR-0022](ADR-0022-composition-root.md), the voice's stand-in `NoVoice` (point 3)

## Context

The core speaks and listens through the `VoiceLink` port (ADR-0016); until now the shell plugged `NoVoice` into it, which refused to speak. `jarvis-voice` holds the parts: the sentence queue `Speaker` and its voices (JAR-99, JAR-100), the microphone capture (JAR-92) and the speech detection (JAR-93). The recognizer arrives with JAR-96. JAR-110 asks for a `VoiceServiceClient` that implements `VoiceLink` on these parts, plugged into `Jarvis::assemble` instead of `NoVoice`, with `jarvis-core` still unaware of `jarvis-voice`, and a start failure shown in `voice.health` that leaves Jarvis usable from the keyboard.

## Decision

1. **`VoiceServiceClient` lives in `jarvis-voice`** and implements the protocol's `VoiceLink`; the shell wires it, the core sees only the trait. `NoVoice` is removed.
2. **The parts are opened through a port, `VoiceParts`**: `speech` gives the voice engine, the loudspeaker and the voice switch; `listening` gives the microphones, the speech detection model and an optional `Transcriber`. `SystemVoice` opens the real ones from `models.lock` under `<data>/models/` (the voices, Silero VAD v6.3); tests give fakes, a voice that fails to start included.
3. **Nothing loads at assembly**: `Jarvis::start` relays the voice's events to the orchestrator first, then starts the voice and the model side by side. The voice opens on a blocking thread, so the window never waits for its models. A sentence sent before it is ready is refused (« the voice is starting »): the turn goes on in text.
4. **One `voice.health` at start**: `ready`; `no_device` when only the microphone is missing (answers are still spoken); `failed` with the first reason otherwise: no voice model installed, no loudspeaker, no speech detection model. A part that failed stays off; the other one runs. A microphone lost later is `no_device`, and `ready` once a command (mode, device) opens it again.
5. **The loudspeaker is `SystemOutput`** (cpal): a sentence is resampled to the device's rate by rubato's FFT resampler, as the microphone is, and written into a wait-free ring of 100 ms (§6.1's stop budget) that the callback reads; a stop raises a flag that the callback reads before its next copy and empties the ring. A stream that fails is opened again at the next sentence.
6. **The listening thread** reads the microphone once a frame (32 ms), feeds the level meter and the `SpeechDetector` (ADR-0033's settings, a history of the longest speech and the audio before it), and waits on its command channel in between. An utterance counts while the conversation is `Active` in `Listen` mode or while the push-to-talk key is held in `Ptt` mode; muted, the microphone is closed. A counted utterance sends `voice.speech_start`; at its end it goes to the `Transcriber`, which gives `voice.final`. With no `Transcriber` (until JAR-96), it is dropped.
7. **`VoiceLink::end_turn`**: the core calls it once after the last sentence of a turn it spoke, so `tts.ended` follows the turn's last sound (the `Speaker` sent it only at the next turn or a stop).

## Consequences

- Jarvis starts with the voice: answers are spoken where a voice model and a loudspeaker exist; elsewhere `voice.health` says why and typing works.
- JAR-96 plugs the recognizer into `ListeningParts::transcriber`; JAR-111 routes the events (wake word, barge-in, follow-up window) and JAR-90 adds the wake word to the listening thread.
- `jarvis-shell` now depends on `jarvis-voice`, so the application links sherpa-onnx.
- The capture ring holds 1 s while the listening thread is busy: a recognizer run on this thread longer than that drops audio, counted and logged. JAR-96 decides whether it runs elsewhere.

## Sources

- JAR-110 and JAR-16 (Linear).
- Project specification §6.1 (voice chain, stop within 100 ms), §6.2.
- [ADR-0016](ADR-0016-orchestrator-and-event-bus.md), [ADR-0022](ADR-0022-composition-root.md), [ADR-0033](ADR-0033-silero-vad-v6.md), [ADR-0035](ADR-0035-speech-engine-voices-and-priority.md).
- [cpal 0.18](https://docs.rs/cpal/0.18) output streams; [rtrb](https://docs.rs/rtrb) wait-free ring.
