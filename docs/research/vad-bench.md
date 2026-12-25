# Speech detection bench: Silero VAD v5, Silero VAD v6, TEN VAD

JAR-84, question 6 of JAR-42, measured on 2026-12-06. Decision: [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md), Silero VAD v6.3.

## Setup

- **Tool**: `jarvis-bench vad` ([setup.md](../setup.md#voice-benches-jarvis-bench)). Each recording is read in 32 ms frames (512 samples at 16 kHz) through the model's hysteresis, as `jarvis_voice::SpeechDetector` reads the microphone. Silero v5 and v6 run through `jarvis_voice::SileroVad`, the code Jarvis runs; TEN VAD through the bench's own adapter.
- **Runtime**: sherpa-onnx 2.0.3, linked statically, 1 ONNX Runtime thread. sherpa-onnx applies the same hysteresis to both families (`silero-vad-model.cc`, `ten-vad-model.cc`): speech starts once frames stay above `threshold` for `min_speech`, goes on above `threshold - 0.15`, ends after `min_silence`. TEN VAD reads 16 ms windows, two per frame.
- **Settings**: `min_speech` 250 ms, `min_silence` 500 ms, `max_speech` 20 s (sherpa-onnx's defaults); thresholds 0.3, 0.4, 0.5, 0.6, 0.7.
- **Machine**: Intel i5-3470 (4 cores, AVX, no AVX2 or FMA), 18 GB, Debian 12, no GPU. Other workers' processes ran during every measure (load average 2 to 9, noted in each report); no compilation and no other bench ran (shared bench lock).
- **Models** (`models.lock`, checked by SHA-256): Silero VAD v5.1.2 (MIT), Silero VAD v6.3 (MIT), TEN VAD as exported by sherpa-onnx (Apache-2.0 with Agora's non-compete conditions).

### Corpus

| Set | Content | Length |
|---|---|---|
| `fr` | 5 excerpts of real French meetings (SUMM-RE, utterances joined by 2.8 s of silence, reference bounds from its annotation) and 1 synthetic French dialogue (Piper, bounds exact to 30 ms): 54 utterances | 416 s |
| `en` | 1 synthetic English dialogue (Piper): 22 utterances | 154 s |
| Noise | `keyboard-computer` (84 s), `keyboard-laptop` (64 s), `music-orchestra` (Brahms, 120 s), `music-vocal` (a sung anthem, 120 s), `tv-newsreel` (Voice of America narration and music, 120 s); Wikimedia Commons, public domain, normalized to -23 LUFS, about the speech's level | 528 s |
| Mixed | Each speech set with each noise looped under it, at 10 dB and 0 dB below the speech's power over its utterances | 5,690 s |

The corpora stay outside the repository (`/root/.local/share/jarvis-bench/`); the noise folder holds a `SOURCES.md` with each file's page, license and SHA-1.

### What is counted

For each reference utterance:

- **missed**: no speech reported between 0.3 s before its start and 0.5 s after its end;
- **start delay**: when the detector said speech had started (the end of that frame) minus the reference start. A start up to 0.3 s early counts as the utterance's own;
- **merged**: speech that started more than 0.3 s before the reference start and still goes on at it (the previous utterance or the noise not yet ended): no start measured;
- **end delay**: when the detector said speech had ended, for the segment holding the utterance's end (the last one started before it), minus the reference end. It holds `min_silence` (500 ms);
- **held**: that segment still going on when the next utterance began: no end measured;
- **cuts**: an end reported inside an utterance, a pause taken for the end of speech;
- **false trigger**: speech reported away from every utterance's window. On a noise recording alone, every start is one.

**Audio to keep before a start** is the longest start delay: with less `pre_speech`, the beginning of the slowest-heard utterance would be lost.

## Results at threshold 0.5

| Set | Silero v5 missed | Silero v6 missed | TEN missed | v5 start median / p90 / max | v6 start median / p90 / max | TEN start median / p90 / max |
|---|---|---|---|---|---|---|
| `fr` clean (54) | 6 | 3 | 3 | 443 / 1,022 / 2,019 ms | 354 / 470 / 904 ms | 326 / 634 / 1,377 ms |
| `en` clean (22) | 0 | 0 | 0 | 335 / 384 / 702 ms | 325 / 382 / 910 ms | 286 / 503 / 942 ms |
| All noises at 10 dB (380) | 30 | 23 | 44 | | | |
| All noises at 0 dB (380) | 59 | 33 | 75 | | | |
| `fr` + computer keyboard at 0 dB | 21 | 14 | 21 | 646 / 2,866 / 9,576 ms | 544 / 1,544 / 3,715 ms | 910 / 3,369 / 10,518 ms |
| `fr` + orchestra at 0 dB | 12 | 9 | 14 | 542 / 1,509 / 2,909 ms | 448 / 1,018 / 2,166 ms | 536 / 2,048 / 3,651 ms |

The utterances missed on clean speech are single words of 0.12 to 0.39 s in the real meetings (« ouais », « tac », « non », « hein », « et », « qui »), about as short as `min_speech` or shorter: not requests. v6 misses « ouais », « tac » and « non »; v5 the same and « et », « qui », « hein » (0.26 to 0.34 s).

End delay, clean speech, median / p90: v5 624 / 735 ms (`fr`), 591 / 612 ms (`en`); v6 638 / 729 ms, 592 / 620 ms; TEN 694 / 728 ms, 565 / 580 ms. With `min_silence` at 500 ms, all three report the end about 100 ms after the silence started.

### Noise alone (no speech to detect)

| Noise | Silero v5 | Silero v6 | TEN |
|---|---|---|---|
| Keyboard, computer (84 s) | 0 | 0 | 1 (4.7 s) |
| Keyboard, laptop (64 s) | 0 | 0 | 0 |
| Orchestra (120 s) | 0 | 0 | 2 (7.6 s) |
| Sung anthem (120 s) | 1 (5.0 s) | 13 (68.1 s) | 2 (8.3 s) |
| Television newsreel (120 s) | 12 (113.5 s) | 14 (112.9 s) | 9 (115.0 s) |

Starts reported (seconds reported as speech). The newsreel is narrated: detecting it is right, and the wake word, not the detector, keeps a television from opening a turn. v6 takes singing for speech; v5 does much less.

### Thresholds

Clean utterances missed, then noise at 10 dB and at 0 dB, then starts on the sung anthem:

| Threshold | Silero v5 | Silero v6 | TEN |
|---|---|---|---|
| 0.3 | 6, 24, 48, 1 | 1, 12, 24, 8 | 0, 3, 4, 6 (and 13 on keyboards and orchestra) |
| 0.4 | 6, 27, 51, 1 | 2, 17, 27, 10 | 0, 19, 19, 4 (and 11) |
| 0.5 | 6, 30, 59, 1 | 3, 23, 33, 13 | 3, 44, 75, 2 (and 3) |
| 0.6 | 7, 37, 70, 1 | 3, 29, 41, 10 | 9, 71, 112, 2 (and 3) |
| 0.7 | 8, 40, 78, 1 | 4, 35, 55, 3 | 13, 96, 150, 0 (and 1) |

Silero v6 misses fewer utterances than v5 at every threshold, under every noise. TEN VAD hears everything at 0.3 but then triggers on keyboards and music, and falls behind both Silero models above 0.4. No threshold beats sherpa-onnx's 0.5 for v6 on both counts: below, singing holds the detector longer; above, more utterances are missed under noise.

### Audio to keep before a start

The longest start delay of v6 at 0.5 was 0.91 s on clean speech (`en`) and 1.09 s under noise at 10 dB; at 0 dB, 3.7 s under a keyboard, an utterance heard only at its second word. **`pre_speech` = 1.2 s** covers every clean and 10 dB case, with about 3 frames to spare. sherpa-onnx's own segments start `min_speech` plus 2 windows (314 ms) before the detection, which cuts the slower starts measured here.

## Time and CPU

Unpaced, at threshold 0.5, the clean speech, the speech under each noise at 10 dB and the noises alone (3,927 s of audio, 122,710 frames per run):

| Model | Load | Mean | p99 | Max | Frames over 32 ms | Real-time factor |
|---|---|---|---|---|---|---|
| Silero v5 | at rest | 0.253 ms | 0.559 ms | 14.9 ms | 0 | 0.0079 |
| Silero v5 | `stress-ng --cpu 4` | 0.403 ms | 3.37 ms | 20.2 ms | 0 | 0.0126 |
| Silero v5 | `nice -n 10 stress-ng --cpu 4`, bench at nice 0 | 0.291 ms | 1.18 ms | 21.5 ms | 0 | 0.0091 |
| Silero v6 | at rest | 0.232 ms | 0.691 ms | 7.7 ms | 0 | 0.0073 |
| Silero v6 | `stress-ng --cpu 4` | 0.360 ms | 3.27 ms | 28.3 ms | 0 | 0.0113 |
| Silero v6 | `nice -n 10 stress-ng --cpu 4`, bench at nice 0 | 0.240 ms | 0.90 ms | 21.2 ms | 0 | 0.0075 |
| TEN | at rest | 0.264 ms | 0.414 ms | 3.3 ms | 0 | 0.0083 |
| TEN | `stress-ng --cpu 4` | 0.445 ms | 3.38 ms | 20.4 ms | 0 | 0.0139 |
| TEN | `nice -n 10 stress-ng --cpu 4`, bench at nice 0 | 0.315 ms | 1.03 ms | 19.3 ms | 0 | 0.0099 |

No frame took longer than the 32 ms it lasts, at rest or under load: the detector never falls behind the microphone. With the load below the bench's priority, as the voice threads will run, the p99 stays about 1 ms.

At microphone pace (`--paced`, at rest), on the corpus `ab`: one real meeting excerpt of `fr` alone (`real-012c_EBPZ.wav`, 74 s, 10 utterances), the process CPU, in % of one core:

| Model | Process CPU, mean | Peak (0.5 s sample) | Per frame, mean / max | Load average at start |
|---|---|---|---|---|
| Silero v5 | 2.4 % | 18.2 % | 0.68 / 1.70 ms | 4.2 |
| Silero v6 | 1.9 % | 4.2 % | 0.56 / 1.15 ms | 1.4 |
| TEN | 2.2 % | 4.1 % | 0.67 / 1.22 ms | 1.1 |

About 2 % of one core, 0.5 % of the 4-core machine: within ENF-02's 3 % at rest, with room for capture and the wake word. The bench's own threads (the resource monitor, the frame pacing) are in these figures; `jarvis-voice`'s `examples/vad_cpu.rs` (removed; last in commit `9e2ca7d0`), which ran the detector alone, measured 0.7 % of one core for Silero v5 (JAR-93). A paced frame costs more than an unpaced one (0.56 ms against 0.23 ms for v6): the processor idles and cools its caches between frames.

## Reproduce

```sh
jarvis-bench vad --engine silero --name silero-v6 --model <models>/silero-vad-v6/silero_vad.onnx \
  --corpus <corpus>/fr --corpus <corpus>/en --noise <noise> \
  --thresholds 0.3,0.4,0.5,0.6,0.7 --snr-db 10,0 --out <reports>
```

Reports of these runs: `/root/.local/share/jarvis-bench/reports/jar-84/` on the reference machine (`sweep/`, `timing/`, `paced/`).
