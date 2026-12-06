# Echo cancellation bench: AEC3 through `sonora`

JAR-103, measured on 2026-12-06. Decision: [ADR-0036](../decisions/ADR-0036-echo-cancellation-aec3.md).

The reference machine (Intel i5-3470) is where Jarvis must work, not where the specification's figures are judged: every time below is an estimate for that machine, and none is a pass or a fail of a spec figure.

## Setup

- **Tool**: `jarvis-bench echo` ([setup.md](../setup.md#voice-benches-jarvis-bench)), then `jarvis-bench stt` on the corpora it writes. Each utterance of a corpus makes one scene: Jarvis speaks from the scene's start; the person starts at 3 s; the microphone hears both, Jarvis through a simulated room, plus a noise floor of -65 dBFS. The microphone goes through `jarvis_voice::EchoCanceller` in reads of 20 ms, as the listening thread will read it, with the whole of Jarvis's speech in its reference.
- **Jarvis**: Coqui's French VITS voice (`vits-coqui-fr-css10`, the voice of `models.lock`, JAR-99) speaking ten answers of `corpus/tts`, 60.9 s, looped.
- **The person**: the 54 utterances of the `fr` corpus of JAR-84 and JAR-85 (5 real meeting excerpts of SUMM-RE and one Piper dialogue, 977 words), each cut 0.2 s before and after its bounds, followed by 2 s of silence.
- **Room**: a direct path after `--delay-ms`, then an exponential tail of noise decaying by 60 dB over `--rt60-ms`, 12 dB under the direct path (Polack's statistical model). The echo is scaled to the voice's power by `--voice-to-echo-db`; the ICASSP 2021 AEC Challenge mixes between -10 and +10 dB.
- **Canceller**: `sonora` 0.3.0, AEC3 only, WebRTC's default tuning, tail 1.1 s.
- **Recognizer**: Nemotron 3.5 streaming 1,120 ms (int8, 2 threads), the proposal of [stt-bench.md](stt-bench.md), fed faster than real time.
- **Machine**: i5-3470 (4 cores, AVX, no AVX2: `sonora` picks SSE2), 18 GB, Debian 12. Other workers ran during every measure (load average 5 to 8); the times are under that load.

## What is measured

- **ERLE**, echo return loss enhancement (ITU-T G.168): the microphone's power over the canceller's output's, while only the echo is there, from 1 s (AEC3's first second to converge) to the person's start.
- **Voice kept**: the canceller's output against the voice alone, in power, over the utterance. A power average: it hides the gaps the suppressor cuts (below).
- **Voice over echo**: the utterance's power over the echo's alone, before and after the canceller.
- **Word error rate** on three corpora: the voice alone, the microphone, the canceller's output.
- **Real-time factor**: the canceller's compute time over the scene's length.

## Echo removed

Median over the 54 scenes (min to max in brackets); Jarvis speaks over the whole utterance.

| Room | Voice / echo | ERLE | Voice kept | Voice over echo, before → after |
|---|---|---|---|---|
| 80 ms, RT60 0.3 s | 0 dB | 28.1 dB (9.3 to 29.6) | -4.3 dB | 3.1 → 22.8 dB |
| 80 ms, RT60 0.3 s | -10 dB | 28.1 dB (22.4 to 29.6) | -7.7 dB | 0.7 → 9.9 dB |
| 80 ms, RT60 0.6 s | 0 dB | 14.5 dB (7.8 to 18.8) | -3.1 dB | 2.9 → 11.8 dB |
| 300 ms, RT60 0.3 s | 0 dB | 9.8 dB (8.0 to 29.7) | -5.3 dB | 3.2 → 5.9 dB |
| 500 ms, RT60 0.3 s | 0 dB | 20.6 dB (2.1 to 32.9) | -5.4 dB | 3.4 → 15.1 dB |
| 700 ms, RT60 0.3 s | 0 dB | 18.0 dB (2.5 to 33.0) | 0.6 dB | 3.5 → 9.4 dB |

- **Convergence**: the further the echo, the longer AEC3 takes to find it. With 8 s of Jarvis before the person instead of 3, the median ERLE goes from 28.1 to 31.3 dB at 80 ms, and from 9.8 to 18.4 dB at 300 ms. AEC3 keeps what it learned between answers (ADR-0036), so only Jarvis's first answers in a room pay for it.
- **Delay**: past AEC3's reach (608 ms, ADR-0036) some scenes are not cancelled at all (minimum ERLE about 2 dB at 500 and 700 ms).
- **Reverberation**: a longer room (0.6 s) halves the ERLE in dB: AEC3's linear filter is shorter than the tail.

## Cost

| Load | Real-time factor, median (max) |
|---|---|
| Other workers only | 0.021 (0.035) |
| `stress-ng --cpu 4` at the bench's priority | 0.040 (0.158) |

About 2 % of one core while Jarvis speaks, nothing at rest (the canceller passes the microphone as it is). Under a load on every core, the slowest scene still ran six times faster than real time: the canceller keeps up with the microphone on this machine.

## The person's voice while Jarvis speaks

AEC3's suppressor lowers each frequency where it thinks echo is left. While Jarvis and the person speak at once (double talk), it also cuts the person: over 100 ms frames, the output alternates between the voice's level and stretches 20 to 40 dB under it. The power average (« voice kept », -4 dB) hides this; the recognizer does not:

| Corpus (80 ms, 0 dB, Jarvis over the whole utterance) | Word error rate | Deleted words |
|---|---|---|
| Voice alone | 31.9 % | 248 |
| Microphone, no canceller | 113.2 % | 159 (and 318 inserted: Jarvis's words) |
| Canceller's output | 85.7 % | 778 |

These three runs predate the 2 s of silence after each scene: without it the streaming recognizer never decodes its last chunk, since its `finish` feeds no padding after the audio (a follow-up for the recognizer). With the silence, the voice alone reads 29.8 %; the same utterances in their long recordings read 19.8 % ([stt-bench.md](stt-bench.md)), cut short they lose their context.

AEC3's adaptive filter alone (the suppressor made transparent: the largest thresholds `sonora-aec3` 0.3's `validate` accepts) removed only 4.0 dB of echo on the CI mix, against 25.7 dB with the suppressor: not a way out.

In Jarvis the person does not speak over a whole answer: speech detected during Jarvis's voice is a barge-in, which cuts the answer (spec §6.2, under 200 ms). The bench's `--jarvis-stops-after-ms` stops Jarvis that long after the person's start:

| Jarvis (80 ms, 0 dB) | ERLE | Voice kept | Voice over echo, before → after | Word error rate, canceller's output |
|---|---|---|---|---|
| Over the whole utterance | 28.1 dB | -4.3 dB (-15.5 to -0.7) | 3.1 → 22.8 dB | 85.7 %, before the 2 s of silence (above) |
| Stops 700 ms after the person's start | 28.5 dB | -1.0 dB (-11.4 to 0.0) | 0.0 → 26.1 dB | 26.9 % |
| Stops 1.3 s after the person's start | 28.6 dB | -1.7 dB (-12.1 to -0.1) | 0.4 → 24.3 dB | not measured |

700 ms leaves 500 ms to detect the speech, then §6.2's 200 ms to stop; 1.3 s is the longest start delay of Silero v6 measured (1.09 s, [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md)) plus those 200 ms. The voice alone, through the same recognizer: 29.8 %. Once Jarvis stops, AEC3's suppressor lets the voice through: with a stop at 700 ms the canceller's output reads as well as the voice alone (26.9 %, within the run's spread), and its « voice kept » goes from -4.3 to -1.0 dB. Cancellation and barge-in together keep the person heard; a barge-in missed through the cut voice would not, which JAR-15 measures on the speech detector.

## What this does not measure

- A real loudspeaker and microphone: their nonlinearity (a small loudspeaker driven hard) is not simulated, and AEC3's linear filter cannot model it.
- A delay that changes during a session (Bluetooth).
- Speech detection on the canceller's output: whether a barge-in is detected through the cut voice is JAR-15's to measure with the `SpeechDetector`.
