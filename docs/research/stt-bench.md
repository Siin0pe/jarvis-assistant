# Streaming speech recognition bench (JAR-85)

Measured on 2026-12-05 and 2026-12-06 with `jarvis-bench stt` (JAR-83) and the real sherpa-onnx 2.0.3 engines added by JAR-85. This page holds the numbers and the proposal; the final choice, its ADR if one is needed, and `voice.md` are JAR-88.

## Proposal

**Nemotron 3.5 ASR Streaming, 1.12 s chunks, int8, through `StreamingTransducer`, 3 threads, end of utterance after 800 ms of silence, 1 s of audio replayed after each end of utterance, the voice threads above the other applications.**

- It is the only model measured that is accurate in French and English and keeps up with real time on this machine: WER 17.4 % in French and 3.1 % in English, RTF 0.71 at rest with 3 threads, final text 2.0 s after the end of speech (median).
- Under `stress-ng --cpu 4` at the **same** priority as Jarvis, no model keeps up (Nemotron 1.12 s: RTF 1.59 with 2 threads). **With the voice above the load** (`stress-ng` at `nice 10`, the bench at `nice 0`), Nemotron 1.12 s passes under RTF 1: **0.82 with 3 threads, 0.91 with 2**, final text 2.2 to 2.4 s after the end of speech (median), 3.0 to 3.3 s at p90. **Raising the priority of the audio and speech recognition threads is therefore a requirement** for JAR-96 and JAR-99 (`THREAD_PRIORITY_ABOVE_NORMAL` on Windows, a nice value or `SCHED_*` on Linux and macOS, behind a trait per system, ADR-0014).
- The proposed thresholds are partly met: RTF ≤ 0.5 at rest is **not** met (0.71 with the proposed settings, 0.58 at best without the replay after silence); RTF < 1 under load with 2 threads is met only with the higher priority (0.91). 3 threads leave more margin (0.82) and are proposed.
- It is a streaming transducer, as `architecture.md` planned: no ADR is needed.

French accuracy stays far from §6.1's 12 % on this corpus (17.4 % WER), but most of the corpus is spontaneous meeting speech; on clean synthetic French Nemotron 1.12 s makes 2.9 % errors. Short spoken commands are measured on a real recording by JAR-76.

## Machine and method

- Intel Core i5-3470 (Ivy Bridge, 4 cores, 4 threads, AVX without AVX2 or FMA), 18 GB, no GPU, Linux. The target PCs are newer: these numbers are a realistic worst case.
- One measure at a time, under the bench lock shared with the speech synthesis bench (JAR-86), never while a compilation ran (the script waited for it). Before 20:55 on 2026-12-05, a process of another project used one core of four: the measures taken then were discarded and redone.
- Replay **paced** at real time in 20 ms frames, as a microphone delivers them (`Pace::Paced`). RTF is the engine's compute time over the audio's length; the delays are measured from the end of each reference utterance. A model with RTF > 1 falls behind and its delays grow without bound (the 20 to 40 s delays below).
- Under load: `stress-ng --cpu 4` started by the bench (`--load-cpu 4`), at the same priority; or at `nice 10` with the bench at `nice 0`, which lowers the load rather than raising the voice: not a measure of any system's setting ([s2-voice-chain.md](s2-voice-chain.md#the-voice-threads-priority)).
- WER after the bench's normalization (case, punctuation, numbers spelled out). Language: only the label the model gives when it writes one (`metrics/language.rs`); Nemotron in sherpa-onnx 2.0.3 writes no language tag, so the bench counts no language for it.
- « Early finals »: final texts given while the speaker was still inside a reference utterance, that is, an utterance cut by a pause. An upper bound: a final given late, once the next utterance has started, also counts.

### Corpus

Built locally with `crates/jarvis-bench/corpus/compact.py` from two-track meeting corpora (synthetic speech and SUMM-RE), never committed:

| Corpus | Audio | Utterances | Words | Content |
|---|--:|--:|--:|---|
| `fr` | 415 s | 54 | 977 | 43 s of synthetic French (Piper), 5 extracts of real French meetings (SUMM-RE, CC BY-SA 4.0), about 45 s of speech each |
| `en` | 154 s | 22 | 358 | 92 s of synthetic English (Piper) |

`compact.py` keeps one speaker's track, merges segments closer than 1 s, and puts 2.5 s of silence between utterances. Real English speech was not available: the English numbers are on synthetic speech only.

## Results

### All models, at rest

2 threads, end silence 800 ms. Nemotron rows here use the adapter's first replay (see [why the first measure was slow](#why-the-first-measure-was-slow)).

| Model | Corpus | WER | RTF | Final text, median / p90 | CPU | RAM | Verdict |
|---|---|--:|--:|--:|--:|--:|---|
| Nemotron 1.12 s int8 | fr | 17.3 % | 0.83 | 2.1 / 2.8 s | 166 % | 789 MiB | kept |
| Nemotron 1.12 s int8 | en | 2.8 % | 0.75 | 1.9 / 2.4 s | 156 % | 774 MiB | kept |
| Nemotron 560 ms int8 | fr | 16.6 % | 1.25 | 9.2 / 22.7 s | 204 % | 788 MiB | too slow |
| Nemotron 560 ms int8 | en | 3.9 % | 1.29 | 25.3 / 43.1 s | 202 % | 770 MiB | too slow |
| Zipformer streaming FR int8 | fr | 49.3 % | 0.20 | 1.6 / 1.8 s | 58 % | 213 MiB | too inaccurate on real speech (54.6 %), French only |
| Zipformer streaming FR int8 | en | 90.5 % | 0.20 | 1.8 / 2.1 s | 61 % | 199 MiB | French only |
| Parakeet TDT 0.6B v3 int8 | fr | 38.2 % | 1.37 | 13.0 / 47.1 s | 182 % | 1,226 MiB | disqualified |
| Parakeet TDT 0.6B v3 int8 | en | 3.1 % | 0.99 | 7.4 / 10.7 s | 196 % | 926 MiB | too slow |
| Canary 180M Flash int8 | fr | 21.8 % | 2.29 | 36.2 / 103.0 s | 190 % | 660 MiB | too slow |
| Canary 180M Flash int8 | en | 4.7 % | 1.51 | 43.4 / 80.9 s | 197 % | 442 MiB | too slow |

WER on the French corpus split by speech kind:

| Model | Synthetic (137 words) | Real meetings (840 words) |
|---|--:|--:|
| Nemotron 1.12 s | 2.9 % | 19.6 % |
| Nemotron 560 ms | 7.3 % | 18.1 % |
| Canary 180M | 9.5 % | 23.8 % |
| Parakeet v3 | 5.8 % | 43.5 % |
| Zipformer FR | 16.8 % | 54.6 % |

- **Parakeet v3** detects the language itself and cannot be told it: on real French speech it switched to English and wrote translated sentences (89.7 % WER on one meeting). Disqualified for a bilingual assistant.
- **Canary** must be told the language beforehand (`src_lang`), which a bilingual assistant does not know, and is too slow.
- Parakeet and Canary transcribe only whole audio: the bench passes them over the stream in a sliding window (re-transcribed every second, partials of the words two passes agree on), cut by the `SpeechDetector`. That costs a pass per second of speech.
- **Language**: Nemotron gives no language tag in sherpa-onnx 2.0.3, so the bench counts no language for it; the earlier figures (47 of 49 in French, 20 of 22 in English) came from function words, since removed. No measured model gives a usable language: JAR-96 detects it from the text, or JAR-15's wake word fixes it.

### Nemotron, threads and load

French corpus, end silence 800 ms, replay 1 s after a text. « After silence » is the replay after an end of utterance without text (next section): the proposed setting is 1 s.

| Model | Threads | Replay after silence | Load | RTF | Final text, median / p90 | Partial, median | CPU |
|---|--:|--:|---|--:|--:|--:|--:|
| 1.12 s | 3 | 1 s | none | 0.71 | 2.0 / 2.9 s | 1.8 s | 190 % |
| 1.12 s | 3 | 1 s | stress-ng at nice 10 | **0.82** | 2.2 / 3.0 s | 1.9 s | 209 % |
| 1.12 s | 2 | 1 s | stress-ng at nice 10 | **0.91** | 2.4 / 3.3 s | 2.1 s | 160 % |
| 1.12 s | 3 | none | none | 0.58 | 2.0 / 2.3 s | 1.6 s | 172 % |
| 1.12 s | 2 | none | none | 0.65 | 2.0 / 2.5 s | 1.7 s | 135 % |
| 1.12 s | 2 | none | stress-ng, same priority | 1.59 | 22.3 / 39.1 s | 21.5 s | 115 % |
| 1.12 s | 3 | none | stress-ng at nice 10 | 0.81 | 2.2 / 3.1 s | 2.1 s | 195 % |
| 1.12 s | 2 | none | stress-ng at nice 10 | 0.96 | 2.4 / 14.1 s | 2.2 s | 146 % |
| 560 ms | 3 | 1 s | none | 1.08 | 4.1 / 13.2 s | 3.9 s | 267 % |
| 560 ms | 3 | none | none | 0.85 | 1.9 / 2.4 s | 1.2 s | 250 % |
| 560 ms | 3 | none | stress-ng at nice 10 | 1.15 | 5.6 / 13.7 s | 5.1 s | 247 % |
| 560 ms | 2 | none | stress-ng at nice 10 | 1.19 | 8.0 / 13.9 s | 7.3 s | 182 % |

English, Nemotron 1.12 s, 3 threads, replay 1 s / 1 s, at rest: WER 3.1 %, RTF 0.61, final text 1.8 / 2.3 s.

Under load the two replays give the same RTF within the spread of a loaded machine (0.82 against 0.81, 0.91 against 0.96): the gap seen at rest (0.71 against 0.58) is smaller than the noise there.

With the first replay, under `stress-ng` at the same priority, 3 threads did no better than 2 (RTF 1.99 against 1.92): the 4 load processes take the cores whatever the thread count. Only the priority helps.

The 1.12 s chunks cost less than the 560 ms ones (0.58 against 0.85 at 3 threads): the encoder runs half as often. They make the partial text later (1.6 s against 1.2 s) but not the final one.

### Replay after an end of utterance

When sherpa-onnx finds an end of utterance, the adapter resets the stream. It first gave the fresh stream the last 1 s again after a text and 2.5 s after an end without text (rule 1, 2.4 s of silence, which can fire just as speech starts), on the idea that the reset drops the audio not yet decoded. **It does not**: `OnlineStream::Reset` keeps that audio and only moves its counters, while the recognizer starts the encoder and decoder states afresh (sherpa-onnx's source, 1.13.8 and 2.0.3: « We only update counters. The underlying audio samples are not discarded »). What the replay does is give the fresh encoder left context for the next sentence; it is appended after the audio still waiting, so up to one chunk is decoded twice. Every replayed second costs a decode. Nemotron 1.12 s, 3 threads, French, at rest:

| Replay after text / after silence | RTF | WER | Deletions |
|---|--:|--:|--:|
| 1 s / 2.5 s (first) | 0.72 | 17.3 % | 87 |
| 1 s / none | 0.58 | 19.8 % | 124 |
| 0.5 s / none | 0.57 | 19.0 % | 97 |
| 1 s / 1 s (proposed) | 0.71 | 17.4 % | 87 |

Dropping the replay after silence saves a fifth of the compute but loses words at the start of sentences (deletions 87 → 124); English WER went from 2.8 % to 6.4 % (3.1 % with 1 s after silence). 1 s after silence keeps the accuracy of 2.5 s for the same compute, because rule 1 fires every 2.4 s during a long silence and each fire replays: the cost grows with the replay. The settings are fields of `TransducerSettings` (`replay_after_text`, `replay_without_text`) so JAR-96 can tune them.

**Leads for JAR-96, not measured:** the left context could be kept without decoding audio twice by not resetting at all (keeping the text already given and sending only what follows), if sherpa-onnx's endpoint can be used that way; and a longer rule 1 (no end of utterance in silence without text) would remove these replays in silence; it needs a measure of the words lost when speech starts after a long silence.

### End-of-utterance silence

Nemotron 1.12 s, 3 threads, French, first replay:

| End silence | WER | Final text, median / p90 | Utterances cut by a pause (of 54) |
|---|--:|--:|--:|
| 500 ms | 18.3 % | 1.6 / 2.3 s | 25 |
| 800 ms | 17.3 % | 2.0 / 2.7 s | 10 |
| 1,200 ms | 15.5 % | 2.4 / 2.9 s | 5 |

**Recommended: 800 ms.** 500 ms cuts half the meeting utterances at a hesitation; 1,200 ms gains 2 points of WER but adds 0.4 s to every answer, against ENF-01's 1.5 s median for the first word heard. The final text arrives about 1.2 s after the silence ends: the 1.12 s chunk must fill before the end is seen. Real commands are shorter and have fewer pauses than meetings: JAR-76 can re-check 800 ms on them.

### A sentence cut by a hesitation

JAR-423, 2026-12-24, on the listening chain (`OfflineListening`: Silero v6, Nemotron, light model, in a conversation), with the audio of three synthetic French voices (Piper siwis, tom and upmc). **Synthetic speech, not spontaneous speech**: it shows what the rule does with the recognizer's text, not how long people hesitate.

- 30 requests said in two parts with 1.1, 1.4, 1.7 or 2 s of silence between them (« Mets un minuteur de, euh … dix minutes »).
- 36 finished requests.

| End of utterance | Cut requests that reach the core whole | Finished requests: final after the end of speech, median / longest |
|---|--:|--:|
| 800 ms for every text | 2 of 30 | 1.07 / 1.08 s |
| 2 s when the text stops in the middle of a sentence | **19 of 30** | 1.07 / 1.53 s |

The 11 requests still cut end on a word the recognizer changed or left out (« la recette des » written « la recetter ») or on a finished word (« est-ce que tu peux »); the core joins their rest when the model has not answered yet ([ADR-0133](../decisions/ADR-0133-unfinished-requests.md)), which this chain does not measure. Three finished requests wait longer because the last word is not decoded yet when 800 ms have passed: the text then stops on « à », and the wait brings « Lyon », which the 800 ms rule lost.

#### An order that ends on its pronoun

JAR-423, 2026-12-26, same chain and voices (Nemotron alone, no second pass), on a 4-core cloud machine. The recognizer writes « ouvre-le » as « ouvre le » too, and may not have decoded « calculatrice » of « ouvre la calculatrice » when 800 ms have passed. 28 sentences by 3 voices, each at 4 places of the recognizer's 1.12 s chunk.

| End of utterance after « ouvre le », « ferme la »… | 264 clips of 22 orders with a noun (« ouvre la calculatrice »), cut on « la » | 72 clips of 6 orders with a pronoun (« ouvre-le »): final after the end of speech, median |
|---|--:|--:|
| 2 s, as any text that ends on « le » | 0 | 2.34 s |
| 800 ms, as a finished text | **0** | **1.18 s** |

10 of the 72 clips and 2 of the 264 gave no text, with either rule. A pause between « ouvre la » and « porte » is not measured here: the core joins the two, unless the model has answered or called a tool meanwhile. The speech is synthetic, and a slower machine may decode the noun later.

#### What the model makes of a joined request

JAR-423, 2026-12-24, Qwen3.5 4B and 9B Q4_K_M (the files of `models.lock`) on llama-server b13551, processor only, thinking off, with the tools of four plugins and the prompt of `scripts/s1-bench`: `joined-bench.mjs`, 20 pairs of sentences, 2 passes on the 4B and 1 on the 9B. A line passes when the calls are the right ones.

| Request, then what is said within 3 s | Joined, start in the history | Joined, start left out | Replaced by the second sentence |
|---|--:|--:|--:|
| Taken back: « Mets le son à trente », « non attends à cinquante » | 14 of 24 | 11 of 24 | **18 of 24** |
| Someone else speaks: « tu viens manger c'est prêt » | 3 of 6 | **6 of 6** | 3 of 6 |
| A second request | 6 of 6 | 6 of 6 | 6 of 6 |
| Cut in its middle: « Quelle heure est-il à », « Tokyo » | 21 of 24 | 20 of 24 | 20 of 24 |

- A correction joined to its request gave both calls in 10 answers of 48, and other wrong answers in 13: so it replaces it.
- No run did the cut start and the whole request both. The start is left out for the second line, where the model that read it was wrong half the time: a call nobody asked for, or none at all.
- On cut requests the three ways are within one or two answers: a model that reads « Quelle heure est-il à » in the history understands « Tokyo ». The join is worth its other effects: one whole request in the history, and a rest heard when the window has closed.
- Small samples, and written sentences: the list of correction words was written with the same phrases in mind. Real corrections stay to be measured.

Of 248 texts of sentences finished or cut, given alone to the recognizer (sherpa-onnx 1.13.8, the same model), none ended with a punctuation mark; in the chain, 2 of the 36 finished ones did. Its absence says nothing.

## Why the first measure was slow

This bench first measured Nemotron 560 ms int8 at RTF 1.12 to 1.25 on one stream, where sherpa-onnx's own Python decoder ran the same files under 1. Every setting was compared:

| Setting | Python run | Jarvis |
|---|---|---|
| Model | int8, package of 2026-06-11 | int8, same files at 3 threads (RTF 0.73 against 0.73) |
| Library | sherpa-onnx 1.13.8 (Python) | sherpa-onnx 2.0.3 (Rust, static) |
| Provider, decoding | CPU, greedy search | CPU, greedy search |
| Chunks fed | 20 ms frames | 20 ms frames |
| RTF | compute time over audio length | the same |
| Threads | 3 | 2 and 3 |
| Replay after an end of utterance | none | 1 s after text, 2.5 s after silence |

An A/B on the same 74 s of real French speech, unpaced, 3 threads:

| Run | RTF |
|---|--:|
| sherpa-onnx 1.13.8 (Python), no replay | 0.76 |
| sherpa-onnx 1.13.8 (Python), Jarvis's replay | 1.11 |
| `jarvis-bench`, sherpa-onnx 2.0.3, Jarvis's replay | 1.14 |

**The replay explains the gap**: it fed the model 51 % more audio than the recording holds. The sherpa-onnx version is not the cause (1.11 against 1.14 with the same replay). Reading the result only after a decoded chunk, rather than after each 20 ms frame, changed nothing measurable.

## A short take's recovery off the listening thread (JAR-126)

JAR-98 transcribes a short word the stream gave no text for (« oui », « stop ») again on its own: the take said twice, then three times, in a fresh stream, about 3 to 4 s of audio per try. Decoded at once, it held the listening thread for seconds. Four ways were measured with `jarvis-voice`'s `examples/short_recovery_cost.rs` (removed; last in commit `9e2ca7d0`): 74 s of real French speech fed at the microphone's pace (20 ms frames, 3 threads), a recovery asked at 10 s then every 15 s (5 takes from JAR-98's clips, both tries decoded, the worst case). « Lag » is how far the listening thread falls behind the microphone; « longest block » is the longest the thread spent on one 20 ms frame.

| Way | Ambient load (9 to 13, other workers) | + `stress-ng --cpu 4` (load 17) |
|---|---|---|
| Stream alone | lag up to 7.4 s, longest block 2.7 s | lag up to 82 s (RTF about 2), longest block 3.1 s |
| Inline (JAR-98) | recovery 7.2 s median; one block of **9.6 s** | recovery 20.7 s; one block of **21.2 s** |
| Chunked: one chunk of the take per block | recovery 9.5 to 11.8 s median; longest block **2.3 to 2.5 s** | recovery 19.8 s; longest block 7.2 s |
| Batched: as chunked, the take's chunk decoded with the stream's in one call (`decode_multiple_streams`) | recovery 10.9 s; longest block 2.6 s | recovery 21.2 s; longest block 4.4 s |
| Second recognizer on its own thread (3 threads; 1 thread) | **+713 MB resident**, loads in 3.3 s; recovery 19.2 s (21.4 s with 1 thread) | recovery 30.5 s |

No measure is at rest: other workers kept the load at 9 to 17 throughout, so every number is an estimate for this machine only (AGENTS.md, reference machine).

**Chosen: chunked.** A chunk of the take costs what a chunk of the stream costs, so the listening thread never holds a block longer than the stream itself does, and it reads the microphone between them; a recovery takes about as long as inline. A second recognizer doubles the model in memory and competes for the same 4 cores: its recoveries took twice as long and the stream fell behind as much. Batching gave the same recovery time at ambient load and a shorter longest block under `stress-ng` in a single run; it needs the stream and the take decoded together inside `accept`, and stays a lead to measure again at rest. Since JAR-165, while Jarvis speaks, the first 3 chunks of a take are decoded at once: the text of its echo would otherwise drop it.

## Left out

- Whisper, Kyutai and Voxtral: not measured.
- Real English speech, and short spoken commands: JAR-76.
- 4 threads: the guideline for the bench is at most 3 of the 4 cores.
- The 560 ms model with 2 threads under load at the same priority: the 1.12 s model already fails it.
