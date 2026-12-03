# Voice (JAR-12 to JAR-16)

The spec imposes the voice stack (§6.1): `cpal` with echo cancellation, openWakeWord, Silero VAD v5, sherpa-onnx for recognition, Piper through sherpa-onnx for synthesis. See [architecture.md](../architecture.md#voice-chain). This page lists what we know about these pieces and what still needs a prototype.

## sherpa-onnx

Source: [`sherpa-onnx` on docs.rs](https://docs.rs/sherpa-onnx) (v2.0.3, official bindings; examples in `k2-fsa/sherpa-onnx/rust-api-examples`).

- ✅ Speech recognition: streaming Zipformer, plus offline SenseVoice, Parakeet, Whisper, Paraformer and others.
- ✅ VAD: Silero (`silero_vad_remove_silence.rs`).
- ✅ TTS: Piper examples exist in Rust (`vits_tts_lexicon.rs`, `vits_tts_phonemize.rs`).
- ✅ Keyword spotting (`KeywordSpotter`, `keyword_spotter.rs`), a possible fallback if openWakeWord does not fit.
- ⚠️ Links statically by default and **downloads prebuilt libraries at build time** (network needed, unless `SHERPA_ONNX_LIB_DIR` is set). Matters for CI and offline builds.
- 🧪 French recognition quality: the spec's acceptance criterion is a WER under 12 % on the test corpus. Pick the model after measuring.
- 🧪 First-word latency of the whole chain (spec ENF-01: under 1.5 s median): spike S2.

## Wake word

- 🧪 openWakeWord with a model trained for "Jarvis" (spec): training and the ONNX runtime path in Rust to prototype. Acceptance: under 1 false wake per hour of ambient speech, under 5 % missed wakes.

## Alternatives seen

- [`sherpa-rs`](https://github.com/Limit-LAB/sherpa-rs): community fork, has keyword spotting, VAD and TTS. Maintenance not checked. Prefer the official crate.
- Handy's stack (see [research/README.md](README.md#reference-projects)) for audio capture ideas.
