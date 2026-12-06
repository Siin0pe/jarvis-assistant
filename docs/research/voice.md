# Voice (JAR-12 to JAR-16)

The spec imposes the voice stack (§6.1): `cpal` with echo cancellation, openWakeWord, Silero VAD v5 (v6.3 since [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md), after the bench in [vad-bench.md](vad-bench.md)), sherpa-onnx for recognition, Piper through sherpa-onnx for synthesis. See [architecture.md](../architecture.md#voice-chain). This page lists what we know about these pieces and what still needs a prototype.

## sherpa-onnx

Source: [`sherpa-onnx` on docs.rs](https://docs.rs/sherpa-onnx) (v2.0.3, official bindings; examples in `k2-fsa/sherpa-onnx/rust-api-examples`).

- ✅ Speech recognition: streaming Zipformer, plus offline SenseVoice, Parakeet, Whisper, Paraformer and others.
- ✅ VAD: Silero (`silero_vad_remove_silence.rs`).
- ✅ TTS: Piper examples exist in Rust (`vits_tts_lexicon.rs`, `vits_tts_phonemize.rs`). ⚠️ Since sherpa-onnx 2.0 a Piper voice needs a GPL phonemizer, refused: the voices measured without one are in [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md).
- ✅ Keyword spotting (`KeywordSpotter`, `keyword_spotter.rs`), a possible fallback if openWakeWord does not fit.
- ✅ Links statically by default and downloads prebuilt libraries at build time, unchecked, unless `SHERPA_ONNX_LIB_DIR` is set. Decided by [ADR-0025](../decisions/ADR-0025-sherpa-onnx-static-libraries.md) (JAR-81): static, and CI builds from an archive checked by SHA-256.
- 🧪 French recognition quality: the spec's acceptance criterion is a WER under 12 % on the test corpus. Pick the model after measuring.
- 🧪 First-word latency of the whole chain (spec ENF-01: under 1.5 s median): spike S2.

## Wake word

- 🧪 openWakeWord with a model trained for "Jarvis" (spec): training and the ONNX runtime path in Rust to prototype. Acceptance: under 1 false wake per hour of ambient speech, under 5 % missed wakes.
- ⚠️ ONNX Runtime path for openWakeWord (JAR-81): the `ort` crate has release candidates only (2.0.0-rc.15), which ADR-0008 forbids; its prebuilt ONNX Runtime does not link on glibc 2.36 (Kobi). With `load-dynamic`, `ort` 2.0.0-rc.15 loads the `libonnxruntime.so` of sherpa-onnx's shared 2.0.3 archive (ONNX Runtime 1.28.2, glibc 2.16 or later) on the reference machine and runs openWakeWord's three models (`melspectrogram`, `embedding_model`, `hey_jarvis_v0.1`), also in one process with the static sherpa-onnx of `jarvis-voice`. On Windows, a second `onnxruntime.dll` loaded by full path would sit beside the static copy: not tested, no Windows machine. sherpa-onnx's `KeywordSpotter` needs no second runtime.

## Alternatives seen

- [`sherpa-rs`](https://github.com/Limit-LAB/sherpa-rs): community fork, has keyword spotting, VAD and TTS. Maintenance not checked. Prefer the official crate.
- Handy's stack (see [research/README.md](README.md#reference-projects)) for audio capture ideas.
