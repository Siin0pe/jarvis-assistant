# ADR-0080: Jarvis wakes on his name in Nemotron's transcript

- Status: Accepted; the greedy search of point 5 and the half-heard spellings of point 2 superseded by [ADR-0094](ADR-0094-name-boosted-and-heard.md): a beam search with « Jarvis » as hotwords, and the name heard with another first sound where a call stands; the call rule's words and punctuation of point 2 amended by [ADR-0172](ADR-0172-call-rule-by-punctuation.md); the half-heard spellings removed by [ADR-0174](ADR-0174-remove-half-heard-name-lists.md); the call rule of point 2 superseded by [ADR-0197](ADR-0197-the-name-heard-is-enough.md)
- Date: 2026-12-12
- Tickets: JAR-91
- Supersedes: [ADR-0037](ADR-0037-wake-word-feature-models-rebuilt.md) and [ADR-0040](ADR-0040-ort-release-candidate-for-the-wake-word.md); changes point 1 of [ADR-0034](ADR-0034-voice-models.md) (Nemotron's threads)

## Context

A wake word classifier such as openWakeWord's is trained for one word, here on synthetic data, and recalls few of the voices held out of its training; it is a model to train, ship and keep for each word. A wake read in the speech recognizer's transcript needs no trained model.

Jarvis has every part of a wake read in the transcript: Nemotron on the listening thread ([ADR-0043](ADR-0043-listening-thread-recognizer-and-barge-in.md)), the `EchoFilter` (JAR-104), the call rule `Addressing` (JAR-95), `listen.woke` and the listening states (EF-25, EF-28).

## Decision

At rest, Jarvis transcribes with Nemotron what Silero's speech detection finds, and wakes when the name is in the transcript and the call rule confirms it. ENF-02 (under 3 % of the processor at rest) is an accepted risk, to be measured on a microphone; the proofs are synthetic and automatic.

1. **At rest, every utterance is transcribed.** In the `Listen` mode, with `CoreSettings::wake_word` on, the listening thread feeds Nemotron from each speech start Silero finds, with the audio kept before it, until the utterance ends (`Hearing`, `Read::names`). Between utterances nothing is decoded.
2. **The name is read in the final text.** Each final text goes through the `EchoFilter` first (Jarvis saying his own name never wakes him), then through `Addressing::read`: a call sends `voice.wake`, then its request when it holds one (« Jarvis, quelle heure est-il ? »); a mention (« Jarvis a dit… ») or a doubt opens nothing; a text without a spelling of the name opens nothing. The spellings are `Addressing`'s: `j`/`dj` + `arv` + an ending of `NAME_ENDINGS`, the other spellings Nemotron writes (`SPELLINGS`), a `j'` read with the rest of the name, and the half-heard ones only where a call stands. « J'arrive » and « Jervis » are not the name. In a conversation, a call is also a `voice.wake`, which opens the listening window again (JAR-107), and its whole text is the request.
3. **No wake word model.** The listening thread has no wake word port and `ListeningParts` carries none. openWakeWord, the `ort` crate and an ONNX Runtime library of their own are not part of Jarvis: the only ONNX Runtime is the one sherpa-onnx links statically ([ADR-0025](ADR-0025-sherpa-onnx-static-libraries.md)), and `models.lock` lists no wake word model.
4. **The wake has no sensitivity.** `wakeThreshold` is not a setting of `CoreSettings`; a `config.toml` that holds it still loads, since `jarvis-storage` drops that key when it reads the file ([data-and-config.md](../rules/data-and-config.md)). `wakeWord` off means: nothing is transcribed at rest, and only the shortcut and the HUD wake Jarvis.
5. **Nemotron is given `blank_penalty` = 2.0.** sherpa-onnx 2.0.3 applies it to a NeMo transducer such as Nemotron: `online-recognizer-transducer-nemo-impl.h` passes `config_.blank_penalty` to `OnlineTransducerGreedySearchNeMoDecoder`, whose `DecodeOne` subtracts it from the blank's logit before the greedy choice (`online-transducer-greedy-search-nemo-decoder.cc`, `if (blank_penalty > 0) { p_logit[blank_id] -= blank_penalty; }`). A short name outside the model's vocabulary is then written instead of lost to the blank: on the synthetic French set, 86 % of calls wake Jarvis with it against 74 % without ([wake-by-transcript.md](../research/wake-by-transcript.md)).
6. **Nemotron runs on 2 threads.** It decodes every utterance at rest, so its cost at rest counts against ENF-02; JAR-85's bench gives a real-time factor of 0.91 with 2 threads under a load of 4 cores with the voice above it, under real time.
7. **The shortcut stays** the fallback. The journey's microphone step waits for one `listen.woke`, from the transcript, once the listening models are installed, and the step can be passed ([ADR-0072](ADR-0072-onboarding-journey.md), point 2).

## Consequences

- The wake works for any voice Nemotron transcribes, in French and English, with no model trained on the user, and a call carries its request in one breath.
- ENF-02 is at risk: at rest the recognizer decodes every utterance in the room (a television, a conversation). Accepted; to be measured.
- The wake comes when the utterance ends: the endpointer's 800 ms of silence plus Nemotron's last chunk, so a long sentence that ends with the name wakes Jarvis later than a wake word model would.
- Every utterance at rest is transcribed in memory; the text is never logged (ENF-10).
- The proofs are synthetic: synthetic voices through the real Silero and Nemotron (`tests/wake_transcript_model.rs`, [wake-by-transcript.md](../research/wake-by-transcript.md)). No measure on a microphone is made.

## Sources

- sherpa-onnx v2.0.3: [`online-recognizer-transducer-nemo-impl.h`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-recognizer-transducer-nemo-impl.h), [`online-transducer-greedy-search-nemo-decoder.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-transducer-greedy-search-nemo-decoder.cc), [`online-recognizer-impl.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-recognizer-impl.cc) (a transducer whose decoder has more than one output is the NeMo one); the Rust crate's `OnlineRecognizerConfig::blank_penalty` (`sherpa-onnx` 2.0.3, `src/online_asr.rs`).
- The synthetic measure: [wake-by-transcript.md](../research/wake-by-transcript.md).
