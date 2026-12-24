# ADR-0033: Silero VAD v6.3 detects speech, in place of the imposed v5

- Status: Accepted, partially superseded by [ADR-0142](ADR-0142-voice-benches-retired.md) (the `vad` bench no longer stays)
- Date: 2026-12-06
- Tickets: JAR-84 (bench), JAR-42 (question 6), JAR-93 (the detector it configures)

## Context

The spec imposes Silero VAD v5 (§6.1), in 32 ms frames with hysteresis. JAR-42 asked for a bench before fixing the model: Silero VAD v5, Silero VAD v6 and TEN VAD on the same corpus (start and end of speech, triggers on noise, CPU at rest). The winner becomes the fixed model, with an ADR if it is not v5. JAR-93 built the detector behind a `Vad` port with no default setting: the bench sets them, and the audio to keep before a detected start (`pre_speech`).

`jarvis-bench vad` (JAR-84) ran the three models through sherpa-onnx 2.0.3 on the reference machine (i5-3470, no AVX2), on 570 s of speech with a reference (a French corpus of 5 real meeting excerpts and 1 synthetic dialogue, 54 utterances; an English synthetic dialogue, 22 utterances), the same speech under five noises at 10 dB and 0 dB, and the five noises alone (two keyboards, an orchestra, a sung anthem, a television newsreel; public domain), at thresholds 0.3 to 0.7. The full report is [research/vad-bench.md](../research/vad-bench.md).

At threshold 0.5, sherpa-onnx's default:

| | Silero v5.1.2 | Silero v6.3 | TEN VAD |
|---|---|---|---|
| Utterances missed, clean (76) | 6 | 3 | 3 |
| Utterances missed, under noise at 10 dB (380) | 30 | 23 | 44 |
| Utterances missed, under noise at 0 dB (380) | 59 | 33 | 75 |
| Start delay, French, median / p90 / max | 443 / 1,022 / 2,019 ms | 354 / 470 / 904 ms | 326 / 634 / 1,377 ms |
| Triggers on keyboards and orchestra (268 s) | 0 | 0 | 3 |
| Triggers on the sung anthem (120 s) | 1 (5 s) | 13 (68 s) | 2 (8 s) |

The utterances missed on clean speech are single words of 0.12 to 0.39 s in real French meetings (« ouais », « non », « hein »), about as short as the shortest speech (250 ms) or shorter: not requests. TEN VAD's license is Apache-2.0 with Agora's additional conditions (« You may not Deploy the ten-vad in a way that competes with Agora's offerings »): it is not an open source license Jarvis can ship, so TEN VAD was measured as a reference only, and no threshold made it better than Silero v6. Silero v5 and v6 are both MIT, and both run through the same `SileroVad` code (v6 keeps v5's inputs).

## Decision

1. **Silero VAD v6.3** is the speech detection model, in place of v5. It misses half as many utterances under noise as v5, and hears a start sooner (p90 470 ms instead of 1,022 ms on real French speech). Its manifest entry is `silero-vad-v6` in `models.lock`; `SileroVad` reads it unchanged.
2. **Settings** for `SileroVadSettings`: `threshold` 0.5, `min_speech` 250 ms, `min_silence` 500 ms, `max_speech` 20 s, 1 thread. These are sherpa-onnx's defaults (`silero-vad-model-config.h`, v2.0.3); the sweep found no threshold that does better on both misses and noise: 0.3 misses fewer utterances but triggers longer on singing, 0.7 the opposite.
3. **`pre_speech` is 1.2 s**: the longest start delay of v6 was 0.91 s on clean speech and 1.09 s under noise at 10 dB, rounded up by about 3 frames. `history` must hold `pre_speech` plus the longest utterance read back (JAR-15).
4. Known cost: v6 takes a sung voice for speech (13 starts in 2 minutes of an anthem, against 1 for v5). Music with lyrics then keeps the speech recognizer busy. The wake word, not the detector, decides whether Jarvis was called, so it costs CPU, not false turns.

## Consequences

- Spec §6.1 says Silero VAD v5: this ADR supersedes that line. `docs/architecture.md` and `jarvis-voice`'s documentation name v6.
- `jarvis-voice`'s CI tests load v5 (`.github/scripts/sherpa-onnx.mjs`); they move to v6 when the listening thread is wired (JAR-15), in its change.
- The bench (`jarvis-bench vad`) stays to re-measure a new Silero release or other settings.
- The measures use synthetic and meeting audio, not a person speaking to Jarvis: JAR-76's recordings should confirm `pre_speech` and the noise behaviour.

## Sources

- Silero VAD releases v5.1.2 and v6.3, MIT: https://github.com/snakers4/silero-vad
- TEN VAD license: https://github.com/TEN-framework/ten-vad/blob/main/LICENSE
- sherpa-onnx v2.0.3, `silero-vad-model.cc`, `ten-vad-model.cc`, `voice-activity-detector.cc`, `silero-vad-model-config.h`: https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.3/sherpa-onnx/csrc
- Bench report: [research/vad-bench.md](../research/vad-bench.md)
