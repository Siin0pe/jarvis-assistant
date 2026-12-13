# ADR-0034: The S2 voice models: Nemotron 1.12 s for recognition, the voice threads above other programs

- Status: Accepted (2026-12-06); the language of point 1 superseded by [ADR-0090](ADR-0090-recognition-in-the-settings-language.md): the recognizer transcribes in the language of the settings
- Date: 2026-12-06
- Tickets: JAR-88 (this record), JAR-42 (the S2 spike), JAR-84, JAR-85, JAR-86 (the benches), JAR-96 and JAR-99 (the wiring)

## Context

JAR-42 asks to fix one model per stage of the voice chain from benches on the reference machine (Intel i5-3470, 4 cores, no AVX2, no GPU), at rest and under `stress-ng --cpu 4`, and to record each departure from the spec. Speech detection is decided by [ADR-0033](ADR-0033-silero-vad-v6.md) and French synthesis proposed by [ADR-0032](ADR-0032-speech-synthesis-voices.md); speech recognition, measured by JAR-85, has no record yet; the wake word (JAR-91) and the whole idle chain (JAR-87) are not measured. Every number below comes from the summary report, [research/s2-voice-chain.md](../research/s2-voice-chain.md).

Nemotron 3.5 ASR Streaming with 1.12 s chunks is the only model measured that is accurate in French and English and keeps up with real time on this machine (WER 17.4 % FR, 3.1 % EN; RTF 0.71 at rest). Under load at the voice's own priority no model keeps up (RTF 1.59); with the load below the voice, Nemotron does (0.82), and more threads do not replace the priority.

## Decision (proposed)

1. **Speech recognition: Nemotron 3.5 ASR Streaming, 1.12 s chunks, int8**, through `jarvis-voice`'s `StreamingTransducer` (sherpa-onnx's online transducer), one model for French and English. Its `models.lock` entry is `nemotron-3.5-asr-streaming-1120ms-int8` (OpenMDW-1.1). Settings for `TransducerSettings`: 3 threads; end of utterance after 800 ms of silence with text (`end_silence`), 2.4 s without text (`silence_without_text`), 20 s at most (`max_utterance`); 1 s replayed after an end with text and 1 s after an end without (`replay_after_text`, `replay_without_text`); no language forced (`lang: None`), as measured: forcing the turn's language would decode English requests as French. The language of a final text is found in its text, as Nemotron gives none in sherpa-onnx 2.0.3.
2. **The voice threads run above the other applications**: audio capture, speech detection, recognition, synthesis and playback. It is a requirement, not a tuning: without it the recognizer falls behind under load. JAR-96 and JAR-99 set it per system behind a trait ([ADR-0014](ADR-0014-windows-linux-macos.md)): `THREAD_PRIORITY_ABOVE_NORMAL` on Windows, a negative nice asked of rtkit (`MakeThreadHighPriority`) on Linux, the QoS class `USER_INTERACTIVE` on macOS; never a real-time class, which could starve the system. The bench's gap is stronger than these settings give ([why](../research/s2-voice-chain.md#the-voice-threads-priority)): JAR-96 measures each system's real setting against a load at nice 0, and records the systems where the requirement is not met.
3. **The other stages** keep their own records: Silero VAD v6.3 ([ADR-0033](ADR-0033-silero-vad-v6.md)), Coqui VITS CSS10 for French ([ADR-0032](ADR-0032-speech-synthesis-voices.md)). The wake is read in Nemotron's transcript ([ADR-0080](ADR-0080-wake-by-transcript.md)), and the English voice stays open ([options](../research/s2-voice-chain.md#the-english-voice)): this record chooses neither.
4. **JAR-42's recognition threshold** RTF ≤ 0.5 at rest is not met (0.71 with these settings; the other thresholds are checked in the [report](../research/s2-voice-chain.md#jar-42s-proposed-thresholds)). Proposed instead: **RTF < 1 under `stress-ng --cpu 4` with the voice threads above it**, the condition that keeps the text from falling behind.

## Departures from the spec

| Spec | Says | Here | Record |
|---|---|---|---|
| §6.1 | Silero VAD v5 | Silero VAD v6.3 | [ADR-0033](ADR-0033-silero-vad-v6.md), accepted |
| §6.1 | Piper through sherpa-onnx | Coqui VITS CSS10 in French; English open | [ADR-0032](ADR-0032-speech-synthesis-voices.md), proposed |
| §6.1 | French WER < 12 % | 17.4 % on a corpus of mostly spontaneous meeting speech, 2.9 % on synthetic speech | not a departure yet: JAR-76 measures spoken commands on a real recording |
| ENF-01 | first word heard < 1.5 s median, < 3 s p90 | the final text alone comes 2.0 s after the end of speech at rest (2.2 s under load), and the French voice adds 0.1 to 0.15 s, before the language model | open: see below |

**ENF-01 is not met by the voice chain on the reference machine**, before the language model is counted. The report's [leads](../research/s2-voice-chain.md#leads-with-their-numbers) (a shorter end silence, ending on the detector and flushing the last chunk, starting the model on the partial text) leave about 0 to 0.2 s for the language model at the median, all together; JAR-96 measures them. JAR-118 measures the first word from end to end; if it misses ENF-01, the options are changing the number, judging it on a target PC rather than the reference machine, or another approach. This record does not change ENF-01.

## Consequences

- JAR-96 wires Nemotron with these settings in the listening thread, measures the report's leads, and checks the language found in the text on JAR-76's recordings.
- JAR-96 and JAR-99 add the thread priority behind a trait per system; a test checks it is applied where the system allows it, and a refusal (no right to raise it) is logged, never fatal.
- Three recognition threads, two synthesis threads and one detector thread are more than 4 cores, but they rarely work at once: the recognizer works while the user speaks, the voice while Jarvis answers; during an answer only the detector listens for a barge-in.
- Whether the synthesis threads go above llama-server, which generates on the CPU while the voice speaks, is open ([report](../research/s2-voice-chain.md#the-voice-threads-priority)); JAR-118 measures it before the priority is applied to them.
- The new numbers (Nemotron's settings, the threshold of point 4) go into `AGENTS.md`'s table once this record is accepted, not before.
- Spec §6.1 names openWakeWord, Silero VAD v5 and Piper: once ADR-0032 and this record are accepted, the specification should name the models of ADR-0032, ADR-0033 and this record, and the wake read in the transcript of ADR-0080.

## Sources

- JAR-42, JAR-84, JAR-85, JAR-86 (Linear); the spec's §6.1, ENF-01 and ENF-02.
- [research/s2-voice-chain.md](../research/s2-voice-chain.md), [research/stt-bench.md](../research/stt-bench.md), [research/vad-bench.md](../research/vad-bench.md).
- sherpa-onnx v2.0.3, `endpoint.h` (the three endpoint rules), `online-stream.cc` (a reset keeps the audio not yet decoded: « We only update counters »): https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.3/sherpa-onnx/csrc
- [Nemotron 3.5 ASR Streaming model card](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b).
- [`SetThreadPriority`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setthreadpriority) (Windows), [`setpriority(2)`](https://man7.org/linux/man-pages/man2/setpriority.2.html) and [`sched(7)`](https://man7.org/linux/man-pages/man7/sched.7.html) (Linux, autogroup), [rtkit](https://gitlab.freedesktop.org/pipewire/rtkit) (`org.freedesktop.RealtimeKit1`), `pthread_set_qos_class_self_np` in `<pthread/qos.h>` (macOS).
