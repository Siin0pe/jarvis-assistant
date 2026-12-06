# Voice (JAR-12 to JAR-16)

The spec imposes the voice stack (§6.1): `cpal` with echo cancellation, openWakeWord, Silero VAD v5, sherpa-onnx for recognition, Piper through sherpa-onnx for synthesis. The S2 spike (JAR-42) measured the models on the reference machine; its summary is [s2-voice-chain.md](s2-voice-chain.md), and the models it proposes are fixed by [ADR-0034](../decisions/ADR-0034-voice-models.md) once the human accepts it. See [architecture.md](../architecture.md#voice-chain). This page lists what we know about each piece and what still needs a prototype.

## The chain after S2

| Stage | Spec §6.1 | After S2 | State |
|---|---|---|---|
| Speech detection | Silero VAD v5 | Silero VAD v6.3 | ✅ [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md), accepted; bench in [vad-bench.md](vad-bench.md) |
| Wake word | openWakeWord, trained for « Jarvis » | not measured | 🧪 JAR-91 |
| Speech recognition | sherpa-onnx | Nemotron 3.5 ASR Streaming 1.12 s int8, 3 threads, 800 ms end silence | 🧪 [ADR-0034](../decisions/ADR-0034-voice-models.md), proposed; bench in [stt-bench.md](stt-bench.md) |
| Speech synthesis, French | Piper | Coqui VITS CSS10 | 🧪 [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md), proposed |
| Speech synthesis, English | Piper | the human's decision: Supertonic 3 at 5 steps (recommended), another voice, or French only | ⚠️ [s2-voice-chain.md](s2-voice-chain.md#the-english-voice) |
| Thread priority | — | every voice thread above the other applications | ⚠️ required: without it, recognition falls behind under load (Nemotron, 2 threads: RTF 1.59 at equal priority against 0.91 with the voice above); what each system allows without privilege is in [s2-voice-chain.md](s2-voice-chain.md#the-voice-threads-priority) |

## sherpa-onnx

Source: [`sherpa-onnx` on docs.rs](https://docs.rs/sherpa-onnx) (v2.0.3, official bindings; examples in `k2-fsa/sherpa-onnx/rust-api-examples`).

- ✅ Speech recognition: streaming transducers (Nemotron, Zipformer), plus offline SenseVoice, Parakeet, Canary, Whisper, Paraformer and others. Measured by JAR-85: only Nemotron 1.12 s is accurate in French and English and keeps up with real time on the reference machine (WER 17.4 % FR, 3.1 % EN; RTF 0.71 at rest, 0.82 under load with the voice above it).
- ✅ VAD: Silero (`silero_vad_remove_silence.rs`), v6.3 chosen.
- ✅ TTS: Piper examples exist in Rust (`vits_tts_lexicon.rs`, `vits_tts_phonemize.rs`). ⚠️ Since sherpa-onnx 2.0 a Piper voice needs a GPL phonemizer, refused: the voices measured without one are in [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md).
- ✅ Keyword spotting (`KeywordSpotter`, `keyword_spotter.rs`), a possible fallback if openWakeWord does not fit.
- ✅ Links statically by default and downloads prebuilt libraries at build time, unchecked, unless `SHERPA_ONNX_LIB_DIR` is set. Decided by [ADR-0025](../decisions/ADR-0025-sherpa-onnx-static-libraries.md) (JAR-81): static, and CI builds from an archive checked by SHA-256.
- ⚠️ French recognition quality: the spec asks a WER under 12 %. Nemotron makes 17.4 % on a corpus of mostly real meetings, 2.9 % on synthetic French; spoken commands are measured on a real recording by JAR-76.
- ⚠️ A reset of an online stream keeps the audio not yet decoded (`online-stream.cc`, 2.0.3); the replay after an end of utterance gives the fresh encoder left context ([stt-bench.md](stt-bench.md#replay-after-an-end-of-utterance)).

## First word heard (ENF-01)

- ⚠️ Not met by the voice chain alone on the reference machine: the final text comes 2.0 s after the end of speech at rest (2.2 s under load), the French voice adds 0.1 to 0.15 s, and the language model is not counted yet. ENF-01 asks under 1.5 s median.
- 🧪 Leads for JAR-96, with their numbers in [s2-voice-chain.md](s2-voice-chain.md#the-gap-with-enf-01): a 500 ms end silence (1.6 s, measured, more cut utterances), ending the utterance on the detector and flushing the last chunk (about 1.4 s, estimated), starting the language model on the partial text (0.2 s alone, up to about 0.8 s with the flush), 560 ms chunks (too slow under load here).
- 🧪 The end-to-end first word, with the language model, on 50 requests: JAR-118.

## Wake word

- 🧪 openWakeWord with a model trained for "Jarvis" (spec): training and the ONNX runtime path in Rust to prototype. Acceptance: under 1 false wake per hour of ambient speech, under 5 % missed wakes. Compared with continuous transcription and `KeywordSpotter` by JAR-91.
- ⚠️ ONNX Runtime path for openWakeWord (JAR-81): the `ort` crate has release candidates only (2.0.0-rc.15), which ADR-0008 forbids; its prebuilt ONNX Runtime does not link on glibc 2.36 (Kobi). With `load-dynamic`, `ort` 2.0.0-rc.15 loads the `libonnxruntime.so` of sherpa-onnx's shared 2.0.3 archive (ONNX Runtime 1.28.2, glibc 2.16 or later) on the reference machine and runs openWakeWord's three models (`melspectrogram`, `embedding_model`, `hey_jarvis_v0.1`), also in one process with the static sherpa-onnx of `jarvis-voice`. On Windows, a second `onnxruntime.dll` loaded by full path would sit beside the static copy: not tested, no Windows machine. sherpa-onnx's `KeywordSpotter` needs no second runtime.
- ⚠️ openWakeWord's pre-trained `hey_jarvis` model is CC-BY-NC-SA-4.0 (`models.lock`): usable for a prototype, not to ship.

## Still to measure

- 🧪 The voice stop (< 100 ms, §6.1) and the CPU at rest with capture, detection and the wake word (< 3 %, ENF-02): JAR-87. The detector alone takes 0.7 % of one core (1.9 % in the bench process).
- 🧪 Echo cancellation: JAR-78.
- 🧪 Real English speech, spoken commands, real noise, and `pre_speech` on a microphone: JAR-76.

## Alternatives seen

- [`sherpa-rs`](https://github.com/Limit-LAB/sherpa-rs): community fork, has keyword spotting, VAD and TTS. Maintenance not checked. Prefer the official crate.
- Handy's stack (see [research/README.md](README.md#reference-projects)) for audio capture ideas.
