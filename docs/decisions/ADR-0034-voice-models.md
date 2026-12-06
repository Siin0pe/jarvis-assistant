# ADR-0034: The voice models of the S2 spike: Nemotron 1.12 s for recognition, the voice threads above other programs, and the departures from the spec

- Status: Proposed
- Date: 2026-12-06
- Tickets: JAR-88 (this record), JAR-42 (the S2 spike), JAR-84, JAR-85, JAR-86 (the benches), JAR-96 and JAR-99 (the wiring)

## Context

JAR-42 asks to fix one model per stage of the voice chain from benches on the reference machine (Intel i5-3470, 4 cores, AVX without AVX2, no GPU), at rest and under `stress-ng --cpu 4`, and to record each departure from the spec. The benches are done for three stages; the summary report with every number is [research/s2-voice-chain.md](../research/s2-voice-chain.md).

- **Speech detection** is decided: Silero VAD v6.3, [ADR-0033](ADR-0033-silero-vad-v6.md) (accepted).
- **Speech synthesis** is proposed by [ADR-0032](ADR-0032-speech-synthesis-voices.md): Coqui VITS CSS10 for French; the English voice is the human's decision.
- **Speech recognition** was measured by JAR-85 ([research/stt-bench.md](../research/stt-bench.md)) and has no record yet. Nemotron 3.5 ASR Streaming with 1.12 s chunks is the only model measured that is accurate in French and English and keeps up with real time on this machine: WER 17.4 % in French and 3.1 % in English, RTF 0.71 at rest with 3 threads, final text 2.0 s after the end of speech (median). Nemotron 560 ms falls behind under load (RTF 1.15), Zipformer FR misses half the words of real speech, Parakeet TDT v3 translates French into English, and Canary 180M must be told the language and is slower than real time.
- **The wake word** is not measured yet (JAR-91), nor the voice stop and the CPU at rest of a whole chain (JAR-87).

Under `stress-ng --cpu 4` at the voice's own priority, no recognition model keeps up (Nemotron 1.12 s, 2 threads: RTF 1.59), and Coqui's first sound grows from 102 ms to 377 ms. With the load below the voice (`nice -n 10`, the bench at nice 0), Nemotron runs at RTF 0.82 with 3 threads (0.91 with 2) and Coqui's first sound is 145 ms. More threads do not replace the priority: at equal priority 3 threads did no better than 2 (RTF 1.99 against 1.92).

## Decision (proposed)

1. **Speech recognition: Nemotron 3.5 ASR Streaming, 1.12 s chunks, int8**, through `jarvis-voice`'s `StreamingTransducer` (sherpa-onnx's online transducer), one model for French and English. Its `models.lock` entry is `nemotron-3.5-asr-streaming-1120ms-int8` (OpenMDW-1.1). Settings for `TransducerSettings`: 3 threads; end of utterance after 800 ms of silence with text (`end_silence`, rule 2), 2.4 s without text (`silence_without_text`, rule 1), 20 s at most (`max_utterance`, rule 3); 1 s replayed after an end with text and 1 s after an end without (`replay_after_text`, `replay_without_text`); no language forced (`lang: None`), as measured: forcing the turn's language would decode English requests as French. The language of a final text is found in its text, as Nemotron gives none in sherpa-onnx 2.0.3.
2. **The voice threads run above the other applications**: audio capture, speech detection, recognition, synthesis and playback. It is a requirement, not a tuning: without it the recognizer falls behind under load. JAR-96 and JAR-99 set it per system behind a trait ([ADR-0014](ADR-0014-windows-linux-macos.md)): `THREAD_PRIORITY_ABOVE_NORMAL` on Windows (no privilege needed); on Linux a negative nice needs `CAP_SYS_NICE` or `RLIMIT_NICE`, so the thread asks rtkit over D-Bus for a negative nice (`MakeThreadHighPriority`) as audio servers do; on macOS the QoS class `USER_INTERACTIVE`. Never a real-time class, which could starve the system. The bench lowered the load (`nice 10`) rather than raising the voice, a stronger gap than a small negative nice gives (a CFS weight ratio of about 9 to 1; nice -1 is about 1.25 to 1), so where a system refuses or gives less, recognition may still fall behind under load: JAR-96 measures each system's real setting against a load at nice 0, and records the systems where the requirement is not met.
3. **The chain**, stage by stage: Silero VAD v6.3 ([ADR-0033](ADR-0033-silero-vad-v6.md)); the wake word left to JAR-91 (openWakeWord stays the spec's model until then); Nemotron 1.12 s (above); Coqui VITS CSS10 for French ([ADR-0032](ADR-0032-speech-synthesis-voices.md)); the English voice left to the human, between Supertonic 3 at 5 steps (JAR-86's recommendation), another voice to find, and French only for now. This record does not choose it.
4. **JAR-42's proposed thresholds**, for the human to confirm or change at this record's review:
   - recognition RTF ≤ 0.5 at rest with 2 threads is not met (0.65; 0.71 with the proposed settings). Proposed instead: **RTF < 1 under `stress-ng --cpu 4` with the voice threads above it**, the condition that keeps the text from falling behind (0.82 with 3 threads);
   - synthesis first sound < 300 ms at rest: met in French (102 ms), not by any English voice measured;
   - CPU at rest < 3 % (ENF-02): the detector alone takes 0.7 % of one core (1.9 % in the bench process, its own threads included); the whole idle chain is JAR-87's measure.

## Departures from the spec

| Spec | Says | Here | Record |
|---|---|---|---|
| §6.1 | Silero VAD v5 | Silero VAD v6.3 | [ADR-0033](ADR-0033-silero-vad-v6.md), accepted |
| §6.1 | Piper through sherpa-onnx | Coqui VITS CSS10 in French; English open | [ADR-0032](ADR-0032-speech-synthesis-voices.md), proposed |
| §6.1 | French WER < 12 % | 17.4 % on a corpus of mostly spontaneous meeting speech, 2.9 % on synthetic speech | not a departure yet: JAR-76 measures spoken commands on a real recording |
| ENF-01 | first word heard < 1.5 s median, < 3 s p90 | the final text alone comes 2.0 s after the end of speech at rest (2.2 s under load), and the French voice adds 0.1 to 0.15 s, before the language model | open: see below |

**ENF-01 is not met by the voice chain on the reference machine**, before the language model is counted. The 2.0 s are the 800 ms end silence, then about 1.2 s for the 1.12 s chunk to fill and be decoded. The leads, measured or estimated in the report, are for JAR-96 to measure:

- 500 ms of end silence: final text 1.6 s median (measured), but 25 of 54 meeting utterances cut at a pause instead of 10;
- end the utterance on the detector's end (0.6 s after the end of speech, median) and flush the last chunk: about 1.4 s at rest, estimated from RTF 0.71, with lead one's cost, as the detector ends speech after 500 ms of silence;
- start the language model on the partial text and keep or restart it at the final text: saves 0.2 s alone with 1.12 s chunks, up to the last decode (about 0.8 s) with the flush;
- 560 ms chunks: final text 1.9 s at rest, but slower than real time under load on this machine.

Together these leave about 0 to 0.2 s for the language model at the median. JAR-118 measures the first word from end to end; if it misses ENF-01, the human decides between changing the number, judging it on a target PC rather than on the reference machine, or another approach. This record does not change ENF-01.

## Consequences

- JAR-96 wires Nemotron with these settings in the listening thread, measures the leads above, and checks the language found in the text on JAR-76's recordings.
- JAR-96 and JAR-99 add the thread priority behind a trait per system; a test checks it is applied where the system allows it, and a refusal (no right to raise it) is logged, never fatal.
- Three recognition threads, two synthesis threads and one detector thread are more than 4 cores, but they rarely work at once: the recognizer works while the user speaks, the voice while Jarvis answers; during an answer only the detector listens for a barge-in.
- llama-server, on the CPU of a machine without GPU, generates while the voice speaks: whether the voice threads go above it is open. Above it, synthesis would slow its tokens and could stretch the gaps between sentences; no bench here measured that (the load was `stress-ng`). JAR-118 measures it before the priority is applied to the synthesis threads.
- The new numbers (Nemotron's settings, the thresholds of point 4) go into `AGENTS.md`'s table once the human accepts this record, not before.
- Spec §6.1 names openWakeWord, Silero VAD v5 and Piper: once ADR-0032 and this record are accepted, the specification should name the models of ADR-0032, ADR-0033 and this record.

## Sources

- JAR-42, JAR-84, JAR-85, JAR-86 (Linear); the spec's §6.1, ENF-01 and ENF-02.
- [research/s2-voice-chain.md](../research/s2-voice-chain.md), [research/stt-bench.md](../research/stt-bench.md), [research/vad-bench.md](../research/vad-bench.md).
- sherpa-onnx v2.0.3, `endpoint.h` (the three endpoint rules), `online-stream.cc` (a reset keeps the audio not yet decoded: « We only update counters »): https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.3/sherpa-onnx/csrc
- [Nemotron 3.5 ASR Streaming model card](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b).
- [`SetThreadPriority`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setthreadpriority) (Windows), [`setpriority(2)`](https://man7.org/linux/man-pages/man2/setpriority.2.html) and [`sched(7)`](https://man7.org/linux/man-pages/man7/sched.7.html) (Linux, autogroup), [rtkit](https://gitlab.freedesktop.org/pipewire/rtkit) (`org.freedesktop.RealtimeKit1`), `pthread_set_qos_class_self_np` in `<pthread/qos.h>` (macOS).
