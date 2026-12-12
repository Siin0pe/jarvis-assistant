# Voice (JAR-12 to JAR-16)

The spec imposes the voice stack (§6.1): `cpal` with echo cancellation, openWakeWord, Silero VAD v5, sherpa-onnx for recognition, Piper through sherpa-onnx for synthesis. The S2 spike (JAR-42) measured the models on the reference machine; its summary is [s2-voice-chain.md](s2-voice-chain.md). The built chain is described in [architecture/voice.md](../architecture/voice.md). This page lists what is known about each piece and what still needs a prototype.

## The chain after S2

Where the chain departs from §6.1, and the record of each choice:

| Stage | Spec §6.1 | Chosen | Record |
|---|---|---|---|
| Speech detection | Silero VAD v5 | Silero VAD v6.3 | [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md); bench in [vad-bench.md](vad-bench.md) |
| Wake word | openWakeWord, trained for « Jarvis » | openWakeWord, run through `ort` | [ADR-0037](../decisions/ADR-0037-wake-word-feature-models-rebuilt.md), [ADR-0040](../decisions/ADR-0040-ort-release-candidate-for-the-wake-word.md); data in [wakeword-data.md](wakeword-data.md) |
| Speech recognition | sherpa-onnx | Nemotron 3.5 ASR Streaming 1.12 s int8, 3 threads, 800 ms end silence | [ADR-0034](../decisions/ADR-0034-voice-models.md); bench in [stt-bench.md](stt-bench.md) |
| Speech synthesis | Piper | Kyutai's Pocket TTS, voices estelle (French) and azelma (English) | [ADR-0042](../decisions/ADR-0042-pocket-tts-voices.md); measures in [voice-pocket.md](voice-pocket.md) |
| Thread priority | — | every voice thread above the other applications | [ADR-0034](../decisions/ADR-0034-voice-models.md); what each system allows is in [s2-voice-chain.md](s2-voice-chain.md#the-voice-threads-priority) |

## sherpa-onnx

Source: [`sherpa-onnx` on docs.rs](https://docs.rs/sherpa-onnx) (v2.0.3, official bindings; examples in `k2-fsa/sherpa-onnx/rust-api-examples`).

- Confirmed: Speech recognition: streaming transducers (Nemotron, Zipformer), plus offline SenseVoice, Parakeet, Canary, Whisper, Paraformer and others. Measured by JAR-85: only Nemotron 1.12 s is accurate in French and English and keeps up with real time on the reference machine (WER 17.4 % FR, 3.1 % EN; RTF 0.71 at rest, 0.82 under load with the voice above it).
- Confirmed: VAD: Silero (`silero_vad_remove_silence.rs`), v6.3 chosen.
- Confirmed: TTS: Piper examples exist in Rust (`vits_tts_lexicon.rs`, `vits_tts_phonemize.rs`). Caution: since sherpa-onnx 2.0 a Piper voice needs a GPL phonemizer, refused: the voices measured without one are in [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md).
- Confirmed: Keyword spotting (`KeywordSpotter`, `keyword_spotter.rs`), a possible fallback if openWakeWord does not fit.
- Confirmed: Links statically by default and downloads prebuilt libraries at build time, unchecked, unless `SHERPA_ONNX_LIB_DIR` is set. Decided by [ADR-0025](../decisions/ADR-0025-sherpa-onnx-static-libraries.md) (JAR-81): static, and CI builds from an archive checked by SHA-256.
- Caution: French recognition quality: the spec asks a WER under 12 %. Nemotron makes 17.4 % on a corpus of mostly real meetings, 2.9 % on synthetic French; spoken commands are measured on a real recording by JAR-76.
- Caution: A reset of an online stream keeps the audio not yet decoded (`online-stream.cc`, 2.0.3); the replay after an end of utterance gives the fresh encoder left context ([stt-bench.md](stt-bench.md#replay-after-an-end-of-utterance)).

## First word heard (ENF-01)

- Caution: Not met by the voice chain alone on the reference machine: the final text comes 2.0 s after the end of speech at rest (2.2 s under load), the French voice adds 0.1 to 0.15 s, and the language model is not counted yet. ENF-01 asks under 1.5 s median.
- To prototype: Leads for JAR-96, with their numbers and costs: [s2-voice-chain.md](s2-voice-chain.md#leads-with-their-numbers).
- To prototype: The end-to-end first word, with the language model, on 50 requests: JAR-118.

## Wake word

- To prototype: openWakeWord with a model trained for "Jarvis" (spec): training and the ONNX runtime path in Rust to prototype. Acceptance: under 1 false wake per hour of ambient speech, under 5 % missed wakes. Compared with continuous transcription and `KeywordSpotter` by JAR-91.
- Caution: ONNX Runtime path for openWakeWord (JAR-81): the `ort` crate has release candidates only (2.0.0-rc.15), which ADR-0008 forbids unless an exception is recorded ([ADR-0040](../decisions/ADR-0040-ort-release-candidate-for-the-wake-word.md) makes it for the wake word); its prebuilt ONNX Runtime does not link on glibc 2.36 (Kobi). With `load-dynamic`, `ort` 2.0.0-rc.15 loads the `libonnxruntime.so` of sherpa-onnx's shared 2.0.3 archive (ONNX Runtime 1.28.2, glibc 2.16 or later) on the reference machine and runs openWakeWord's three models (`melspectrogram`, `embedding_model`, `hey_jarvis_v0.1`), also in one process with the static sherpa-onnx of `jarvis-voice`. On Windows, a second `onnxruntime.dll` loaded by full path would sit beside the static copy: not tested, no Windows machine. sherpa-onnx's `KeywordSpotter` needs no second runtime.
- Caution: openWakeWord's pre-trained `hey_jarvis` model is CC-BY-NC-SA-4.0 (`models.lock`): usable for a prototype, not to ship.

## Still to measure

- To prototype: The voice stop (< 100 ms, §6.1) and the CPU at rest with capture, detection and the wake word (< 3 %, ENF-02): JAR-87. The detector alone takes 0.7 % of one core (1.9 % in the bench process).
- To prototype: Echo cancellation: JAR-78. Its text filter is built (`EchoFilter`, JAR-104), with values proposed from a written corpus; to measure on real echo transcripts once JAR-103 runs on a speaker and a microphone.
- To prototype: Real English speech, spoken commands, real noise, and `pre_speech` on a microphone: JAR-76.

## Alternatives seen

- [`sherpa-rs`](https://github.com/Limit-LAB/sherpa-rs): community fork, has keyword spotting, VAD and TTS. Maintenance not checked. Prefer the official crate.
- Handy's stack (see [research/README.md](README.md#reference-projects)) for audio capture ideas.
