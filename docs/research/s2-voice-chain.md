# Spike S2: the voice chain on the reference machine (JAR-42)

Summary report of the S2 spike, written by JAR-88 from the benches of JAR-84 (speech detection), JAR-85 (speech recognition) and JAR-86 (speech synthesis). No new measure was taken for this page: every number comes from [vad-bench.md](vad-bench.md), [stt-bench.md](stt-bench.md), [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md) and [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md), measured on 5 and 6 December 2026. The models it proposes are fixed by [ADR-0034](../decisions/ADR-0034-voice-models.md), once the human accepts it.

Two questions of JAR-42 are not answered yet: the wake word (question 3, JAR-91) and the voice stop and CPU at rest of a whole chain (questions 4 and 5, JAR-87). The first word heard from end to end, with the language model, is measured by JAR-118 on 50 requests.

## Proposed chain

| Stage | Model | Settings | Source |
|---|---|---|---|
| Speech detection | Silero VAD v6.3 (MIT) | threshold 0.5, `min_speech` 250 ms, `min_silence` 500 ms, `max_speech` 20 s, 1 thread, `pre_speech` 1.2 s | [ADR-0033](../decisions/ADR-0033-silero-vad-v6.md), accepted |
| Wake word | not chosen | openWakeWord stays the spec's model until JAR-91 measures it against sherpa-onnx's `KeywordSpotter` and continuous transcription | JAR-91 |
| Speech recognition | Nemotron 3.5 ASR Streaming, 1.12 s chunks, int8 (OpenMDW-1.1), one model for French and English | 3 threads, end of utterance after 800 ms of silence (rule 2), 2.4 s without text (rule 1), 20 s at most (rule 3), 1 s of audio replayed after an end with text and 1 s after an end without; language found in the text | [stt-bench.md](stt-bench.md), proposed by [ADR-0034](../decisions/ADR-0034-voice-models.md) |
| Speech synthesis, French | Coqui VITS CSS10 (weights BSD-3-Clause) | 2 threads, `min_sentence_chars` 0 | [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md), proposed |
| Speech synthesis, English | **the human's decision**: see [the English voice](#the-english-voice) | | [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md) |
| All voice threads | above the other applications | capture, detection, recognition, synthesis and playback | required by JAR-85 and JAR-86 |

Every stage measured runs through sherpa-onnx 2.0.3 (openWakeWord, if JAR-91 keeps it, runs through `ort`), linked statically ([ADR-0025](../decisions/ADR-0025-sherpa-onnx-static-libraries.md)).

## Machine, versions and method

- **Machine**: Intel Core i5-3470 (Ivy Bridge, 4 cores, 4 threads, AVX and F16C, no AVX2 or FMA), 18 GB, no GPU, no sound device, Debian 12 (glibc 2.36). The target PCs are newer: the numbers are a worst case.
- **Library**: sherpa-onnx 2.0.3 (Rust bindings, static), through `jarvis-voice`'s ports (`Vad`, `SttEngine`, `TtsEngine`) and `jarvis-bench`.
- **Corpus**: 415 s of French (5 extracts of real meetings, SUMM-RE, CC BY-SA 4.0, plus synthetic speech) and 154 s of synthetic English, replayed at microphone pace in 20 ms frames; 5 public-domain noises for the detector; 10 French and 10 English answers for the voices. No real English speech and no spoken command: JAR-76 records them.
- **Loads**, as JAR-42 asks: at rest; `stress-ng --cpu 4` at the bench's priority (« equal priority »); `nice -n 10 stress-ng --cpu 4` with the bench at nice 0 (« voice above »). This lowers the load rather than raising the voice, and it is not what any system's setting gives: nice 0 against nice 10 is a CFS weight ratio of about 9 to 1 (1,024 to 110), a Linux thread raised to nice -1 gets about 1.25 to 1, and Windows' `THREAD_PRIORITY_ABOVE_NORMAL` is one level of strict priority, which preempts normal threads. The « voice above » numbers show what a strong priority gap gives, not what the proposed setting gives on a given system: see [the voice threads' priority](#the-voice-threads-priority).
- One measure at a time, under a shared lock, with no compilation running.

## Numbers

### Speech detection (Silero VAD v6.3, 1 thread)

| | At rest | Equal priority | Voice above |
|---|---|---|---|
| Time per 32 ms frame, mean / p99 (unpaced) | 0.23 / 0.69 ms | 0.36 / 3.27 ms | 0.24 / 0.90 ms |
| Frames over 32 ms | 0 | 0 | 0 |
| CPU at microphone pace | 1.9 % of one core in the bench process, its own threads included; 0.7 % for the detector alone (v5, `examples/vad_cpu.rs`, JAR-93) | | |

Utterances missed: 3 of 76 clean (single words of 0.12 to 0.39 s), 23 of 380 under noise at 10 dB, 33 of 380 at 0 dB. Start heard 354 ms after the reference (median, French), 470 ms at p90; end reported 638 ms after it (median, French), 592 ms in English. Known cost: a sung voice is taken for speech.

### Speech recognition (Nemotron 1.12 s int8, proposed settings)

| | Threads | RTF | Final text after end of speech, median / p90 | Last partial, median | CPU |
|---|--:|--:|--:|--:|--:|
| At rest, French | 3 | 0.71 | 2.0 / 2.9 s | 1.8 s | 190 % |
| At rest, English | 3 | 0.61 | 1.8 / 2.3 s | | |
| Equal priority (2 threads, no replay after silence) | 2 | 1.59 | 22.3 / 39.1 s: falls behind | 21.5 s | 115 % |
| Voice above, French | 3 | **0.82** | 2.2 / 3.0 s | 1.9 s | 209 % |
| Voice above, French | 2 | 0.91 | 2.4 / 3.3 s | 2.1 s | 160 % |

WER: 17.4 % in French (2.9 % on the synthetic part, 19.6 % on real meetings), 3.1 % in English (synthetic). RAM about 790 MiB. The language read from the text was right 47 of 49 times in French and 20 of 22 in English.

At equal priority under load no model measured keeps up with real time; with the voice above the load, Nemotron 1.12 s does. The alternatives were eliminated: Nemotron 560 ms (RTF 1.15 with the voice above the load), Zipformer FR (54.6 % WER on real speech, French only), Parakeet TDT v3 (switches to English and translates French speech), Canary 180M (must be told the language, RTF 2.29), Whisper, Kyutai and Voxtral (too slow on this processor, measured by Kobi).

### Speech synthesis (2 threads, first sound median / p90)

| Voice | At rest | Equal priority | Voice above | WER |
|---|---|---|---|---|
| Coqui VITS CSS10, French | **102** / 536 ms | 377 / 1,095 ms | **145** / 601 ms | 7.0 % |
| Supertonic 3, 5 steps, French | 1,000 / 2,643 ms | 3,074 / 7,029 ms | 1,218 / 3,080 ms | 9.2 % |
| Supertonic 3, 5 steps, English | 1,058 / 2,352 ms | 2,724 / 5,014 ms | 1,288 / 2,690 ms | 3.4 % |
| Supertonic 3, 2 steps, French / English (medians only) | 462 / 536 ms | 1,365 / 1,294 ms | — / 515 ms | 52.6 / 51.7 % |
| Pocket TTS int8, English | 768 ms, real-time factor 1.21 | 1,661 ms | | 21.5 % |
| Piper (reference, needs a GPL phonemizer) | 429 ms | 857 ms | | |

Pocket TTS, the first candidate, is slower than real time on this machine and is rejected (ADR-0032).

### The voice threads' priority

The priority of the voice threads above the other applications is what makes the chain hold under load, more than the thread count:

| Stage | Equal priority | Voice above |
|---|--:|--:|
| Recognition, RTF (Nemotron 1.12 s, 2 threads) | 1.59 | 0.91 |
| Synthesis, first sound median (Coqui, French) | 377 ms | 145 ms |
| Detection, p99 per frame (Silero v6) | 3.27 ms | 0.90 ms |

With 3 recognition threads instead of 2, at equal priority, Nemotron did no better (RTF 1.99 against 1.92 with the first replay): the 4 load processes take the cores whatever the count. JAR-96 and JAR-99 raise the priority, per system behind a trait (ADR-0014).

What each system allows an ordinary user (not measured here, from the systems' documentation):

- **Windows**: `SetThreadPriority` with `THREAD_PRIORITY_ABOVE_NORMAL` needs no privilege, and a higher priority preempts normal threads. Expected to do at least as well as the bench's gap; to measure on Windows.
- **Linux**: lowering a nice value below 0 needs `CAP_SYS_NICE` or a raised `RLIMIT_NICE` (`setpriority(2)`); the non-real-time `SCHED_*` policies can only lower a thread. Without privilege, the way is to ask rtkit over D-Bus for a negative nice (`MakeThreadHighPriority`), as PipeWire and PulseAudio do. With autogroup on (`sched(7)`), nice values only weigh within one session's group: a compilation started from a terminal is another group and gets its own share whatever Jarvis's nice.
- **macOS**: a negative nice needs root; a thread can set its QoS class (`pthread_set_qos_class_self_np`, `QOS_CLASS_USER_INTERACTIVE`) without privilege.

So the requirement may not be met everywhere: on a Linux desktop without rtkit, under a load at nice 0, recognition can fall behind as it did at equal priority. JAR-96 measures each system's real setting against a load at nice 0.

llama-server runs on the CPU too on a machine without GPU, and generates the answer while the voice speaks its first sentences. Whether it counts as « another application » is open: synthesis threads above it would slow its tokens and could stretch the gaps between sentences, which no bench here measured (the load was `stress-ng`, not the model). JAR-118 measures it.

### JAR-42's proposed thresholds

| Threshold | Measured | Met |
|---|---|---|
| Recognition RTF ≤ 0.5 at rest, 2 threads | 0.65 with 2 threads, 0.71 with the proposed 3 threads and replay | no |
| Recognition RTF < 1 under load, 2 threads | 1.59 at equal priority; 0.91 with the voice above | only with the voice above |
| Synthesis first sound < 300 ms at rest | French 102 ms; English 1,058 ms (Supertonic 5 steps) | French only |
| CPU at rest < 3 % (ENF-02) | detector alone 0.7 % of one core (1.9 % in the bench process); with capture and the wake word: JAR-87 | not yet measured |
| French WER < 12 % (§6.1) | 17.4 % on mostly spontaneous meeting speech, 2.9 % on synthetic speech | not on this corpus; JAR-76 measures spoken commands |

## The gap with ENF-01

ENF-01 asks that the first word be heard less than 1.5 s after the end of speech (median), 3 s at the 90th percentile; the announcement « Je vais… » counts as a first word (ADR-0010).

The voice chain alone, without the language model, already takes more than 1.5 s at the median:

| Step | At rest | Voice above the load |
|---|--:|--:|
| End of speech → final text (Nemotron, median) | 2.0 s | 2.2 s |
| Language model: first sentence | not measured (S1, JAR-41; JAR-118) | not measured |
| First sentence → first sound (Coqui, French, median) | 0.10 s | 0.15 s |
| **Total without the model** | **2.1 s** | **2.35 s** |

In English with Supertonic 3 at 5 steps, the first sound adds about 1.1 s at rest and 1.3 s under load, and the English final text comes at 1.8 s median at rest, so about 2.9 s at rest before the model is counted (English was not measured under load).

Where the 2.0 s go: the endpoint waits 800 ms of silence (rule 2), then the final text comes about 1.2 s after the silence ends, because the 1.12 s chunk must fill before the model decodes it and sees the end (stt-bench.md, end silence sweep).

### Leads, with their numbers

Each lead is for JAR-96 (the recognition wiring) to measure; none is decided here.

1. **A shorter end silence** (measured). 500 ms instead of 800 ms brings the final text to 1.6 s median (2.3 s p90), a gain of 0.4 s, but cuts 25 of 54 meeting utterances at a pause instead of 10, and raises the WER from 17.3 % to 18.3 %. Spoken commands are shorter and pause less than meetings: JAR-76's recordings decide whether 500 ms is acceptable. A cut request could be joined to its continuation if speech resumes before the answer is heard, by interrupting the turn (< 200 ms, §6.2) and starting it again with the whole text.
2. **End the utterance on the detector, and flush the last chunk** (estimated, not measured). Silero v6 reports the end of speech 0.6 s after it (median), sooner than the transducer's endpoint. Telling the stream its input is finished (`OnlineStream::input_finished` in sherpa-onnx 2.0.3's Rust API), after some silence as tail padding, decodes the last partial chunk at once instead of waiting for it to fill; a finished stream takes no more audio, so the next utterance opens a new one, and the left context the replay gives must then be fed again: one 1.12 s chunk costs about 0.8 s of compute at RTF 0.71. Estimated final text: about 1.4 s median at rest, a gain of about 0.6 s, to be measured with the cost of a padded chunk and under load (RTF 0.82 gives about 0.9 s per chunk, so about 1.5 s). **Its cost is lead 1's**: the detector ends speech after `min_silence`, 500 ms, the same pause that cut 25 of 54 meeting utterances with the transducer's 500 ms rule, so every hesitation of that length would end the request early. The detector's cuts at 500 ms are not summarized in vad-bench.md; a longer `min_silence` for this use takes back part of the gain (about 0.1 s per 100 ms).
3. **Start the language model on a provisional text** (bounded by the numbers). When the detector reports the end, the orchestrator starts the turn on the partial text, and starts it again (or keeps it) once the final text arrives: if they are equal, the model's prompt processing and first tokens overlap the recognizer's last step. With 1.12 s chunks the last partial is only 0.2 s ahead of the final text (1.8 s against 2.0 s median), because the last words appear only when the last chunk is decoded: on its own this lead saves about 0.2 s plus whatever of the model's time overlaps. Combined with lead 2 the partial and the final text converge, and the saving can reach the model's time to its first sentence, at most the 0.8 s of the last decode. The cost is a wasted model start each time the final text differs, to count on JAR-76's commands.
4. **Smaller chunks** (measured, not viable here). Nemotron 560 ms gives the last partial at 1.2 s and the final text at 1.9 s at rest (3 threads, no replay after silence), but falls behind under load (RTF 1.15 with the voice above). It may fit a newer target PC.
5. **The reference machine** (a question for the human). The i5-3470 is a worst case; ENF-01 does not name a machine. Whether ENF-01 is judged on the reference machine or on a target PC changes what leads 1 to 4 must reach.

Even with leads 1 to 3 together, the chain leaves about 0 to 0.2 s for the language model at the median on the reference machine. JAR-118 measures the real first word; if it misses ENF-01, the spec's number or its machine needs the human's decision.

## The English voice

No English voice measured is fast, intelligible and free of a GPL phonemizer on this machine. The options, for the human to choose (ADR-0032 keeps it open):

| Option | First sound, rest / voice above | WER | License | Cost |
|---|---|---|---|---|
| **Supertonic 3 at 5 steps** (recommended by JAR-86) | 1,058 / 1,288 ms | 3.4 % | OpenRAIL-M weights (use restrictions), MIT code; repository archived on 9 September 2026 | about 1 s more than French before the first word, frequent gaps between sentences (6 to 8 of 16), no maintained upstream |
| **Another voice, to find** | — | — | to check | a VITS model trained on a public domain or free English corpus, read by characters or through a free lexicon; a new bench (VITS LJSpeech, measured: real-time factor 1.7 to 2.2 under load, no stated license on its weights) |
| **French only for now** | — | — | — | Jarvis answers in French only; EF-03 (French and English) is not met until an English voice is chosen |

Supertonic at 2 or 4 steps is faster but loses half or a sixth of the words (WER 52 % and 11 to 17 %).

## Left out

- The wake word (JAR-91), the voice stop and the CPU at rest of a whole chain (JAR-87), echo cancellation (JAR-78).
- Real English speech, spoken commands and real noise (JAR-76).
- The language model's latency (S1, JAR-41) and the end-to-end first word (JAR-118).
