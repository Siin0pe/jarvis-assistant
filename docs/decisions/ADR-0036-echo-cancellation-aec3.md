# ADR-0036: Echo cancellation with WebRTC's AEC3 through `sonora`, run only while Jarvis speaks

- Status: Proposed; the barge-in on speech detected through the canceller superseded by [ADR-0041](ADR-0041-listening-thread-recognizer-and-barge-in.md) (barge-in from the text)
- Date: 2026-12-06
- Tickets: JAR-103 (this decision), JAR-78 (its parent: Jarvis does not hear itself)

## Context

Spec §6.1 puts an echo canceller fed by the speech synthesis output in `AudioCapture` (cpal + AEC3). Without it, on loudspeakers, Jarvis hears its own voice: speech detection starts on it, it would cut itself, and a « stop » said over it is lost. JAR-103 asks for AEC3 between the capture and speech detection, active while Jarvis speaks and a short moment after so that it costs nothing at rest (ENF-02), a setting to turn it off, and a test on mixed files where the echo is strongly reduced and a person's voice kept.

Two maintained Rust ports of WebRTC's AEC3 exist (crates.io, 6 December 2026):

| | `sonora` 0.3.0 | `aec3` 0.5.0 |
|---|---|---|
| What | WebRTC's whole audio processing module (AEC3, noise suppression, AGC2, high-pass filter), pure Rust, with WebRTC's API (`AudioProcessing`, `process_render_f32`, `process_capture_f32`) | AEC3 and other nodes in a graph runtime of its own; the low-level modules also usable alone |
| License | BSD-3-Clause, every sub-crate | MIT OR BSD-3-Clause |
| `rust-version` | 1.91 (MSRV 1.92: fine) | none declared |
| Releases | 0.1 (Feb.), 0.2 (Jul.), 0.3 (Nov. 2026); 1.7 million downloads | 16 releases since Nov. 2025, 0.4 to 0.5 breaking on 5 Dec. 2026; its README says « the API is expected to evolve » |
| SIMD | AVX2+FMA or SSE2 chosen at run time (`sonora-simd`, `cpufeatures`): the reference machine has no AVX2 | `rustfft`'s run-time detection |
| Errors | a wrong format returns `Error`, the output silenced or copied | `Result` on each call |

Kobi (KOB-248, same author, same machine) used `aec3` 0.4's `LinearPipeline` at 16 kHz in 10 ms blocks, with timestamps to align the reference, active during its voice and 2 s after, and the same setting to turn it off.

## Decision

1. **`sonora` 0.3, echo canceller only.** It follows WebRTC's own API, which changes little, declares its MSRV, passes `cargo deny check licenses`, and picks SSE2 on the reference machine. Noise suppression and gain control stay off: speech detection and recognition hear the microphone's level, as Kobi did. AEC3's own high-pass filter stays on (`enforce_high_pass_filtering`, WebRTC's default). `aec3` is not taken while its API moves at each release. AEC3 keeps WebRTC's default tuning, suppressor included: its adaptive filter alone (the suppressor made transparent) removed 4 dB of echo on the CI mix, against 25.7 dB with it, so the person's voice cut by the suppressor during double talk (below) is the price of a Jarvis that does not hear itself.
2. **Where it sits.** `EchoCanceller::process` runs on the listening thread, between `AudioCapture::read` and `SpeechDetector::push`, at 16 kHz mono in blocks of 10 ms; never in the audio callback.
3. **The reference.** `EchoTap` wraps the speaker's `AudioOutput`: each sentence is resampled to 16 kHz (the capture's `rubato` resampler, now shared in `resample.rs`) and written into an `EchoReference`, a wait-free `rtrb` ring, just before it is played. A sentence cut by a stop is cleared from the reference, so the canceller never removes a voice that never sounded. The canceller takes one reference sample per microphone sample, silence when the ring is empty: the two streams move at the microphone's pace, and the reference always comes before its echo, which AEC3 needs (it estimates the delay itself). No timestamps: the listening thread reads the microphone while Jarvis speaks anyway (barge-in needs it), so the reference never waits long.
4. **Only while Jarvis speaks.** At rest (nothing in the reference) the microphone passes as it is, block for block, and AEC3 does not run. AEC3 runs from the first reference sample until `tail` after the last one, then goes back to rest. AEC3 keeps what it learned of the room between answers.
5. **The tail is 1.1 s, proposed**: the echo of the last sample can still arrive as late as AEC3 can reach (its delay estimator covers 5 matched filters of 24 blocks of 4 ms, plus one window of 32: 608 ms in `sonora-aec3` 0.3, `common.rs`), and then rings for the room's reverberation time (0.5 s, the classic figure for a British living room since Perkin et al., in M. Burgess, « The effects of current reverberation times in British living rooms », Institute of Acoustics, which finds today's furnished living rooms well below it: an upper figure). 0.6 s + 0.5 s = 1.1 s. Kobi used 2 s without a measure. Its cost: 1.1 s of AEC3 after each answer.
6. **AEC3's own delay is hidden.** `sonora`'s AEC3 gives a block back 128 samples late (two of its 64-sample blocks; tested). The canceller drops AEC3's first 128 samples when it starts, which are older than the microphone it was given, and pushes the last 128 out with a silent block when it stops: every microphone sample comes out once and in place, so speech detection's positions stay right.
7. **The setting.** `CoreSettings::echo_cancellation` (`echoCancellation` in `config.toml` and on the wire), `true` by default; off, the microphone passes as it is and the reference is thrown away. `PROTOCOL_VERSION` goes to 9. A `config.toml` without the key takes the default, as every key since JAR-105.

## Measures

The CI test (`crates/jarvis-bench/tests/echo_cancellation.rs`) mixes three French sentences of the CI corpus (Jarvis) through a simulated room (80 ms, reverberation 0.3 s, Polack's model) with an English sentence of another voice said over it from 3 s:

| Voice over echo | ERLE, echo alone | Voice kept | Voice over what is left of the echo |
|---|---|---|---|
| 0 dB | 25.7 dB | -3.0 dB | 2.1 dB → 22.0 dB |
| -10 dB | 23.2 dB | -4.3 dB | -0.7 dB → 8.3 dB |

The bench (`jarvis-bench echo`, then `jarvis-bench stt` on its corpora) measures the word error rate on real French recordings with Coqui's French voice as Jarvis: [research/echo-bench.md](../research/echo-bench.md).

## Consequences

- A debug build would fall behind the microphone: the `sonora` crates are built with `opt-level = 3` in the dev profile.
- While Jarvis and the person speak at once, AEC3's suppressor cuts the person's voice in stretches of 20 to 40 dB (about -4 dB on average): over a whole answer, the recognizer loses most of the words ([research/echo-bench.md](../research/echo-bench.md)). Jarvis relies on barge-in (spec §6.2): speech detected through the canceller stops the answer, and the rest of the request comes through: with Jarvis stopped 700 ms after the person's start, the canceller's output reads 26.9 % of word error rate against 29.8 % for the voice alone. Speech detection on the cut voice is JAR-15's to measure.
- AEC3 converges more slowly as the delay grows (median ERLE 9.8 dB at 300 ms after 3 s of Jarvis, 18.4 dB after 8 s), and keeps what it learned between answers.
- The listening thread (JAR-15) owns the canceller and passes `echoCancellation`; the shell's real audio output gets the `EchoTap`. JAR-78's text filter (a sentence heard that is mostly what Jarvis just said) comes on top for what the canceller leaves.
- A delay between the reference and its echo longer than AEC3's reach (608 ms, a slow Bluetooth speaker) is not cancelled: past it, some scenes of the bench kept their echo (ERLE about 2 dB at 500 and 700 ms).
