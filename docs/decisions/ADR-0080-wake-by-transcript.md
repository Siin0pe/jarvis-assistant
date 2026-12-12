# ADR-0080: Jarvis wakes on his name in Nemotron's transcript, not on openWakeWord

- Status: Accepted (decided by the human, 2026-12-12)
- Date: 2026-12-12
- Tickets: JAR-91
- Replaces, for the wake: the use of openWakeWord at rest built by JAR-94 and JAR-130 ([ADR-0040](ADR-0040-ort-release-candidate-for-the-wake-word.md) still covers `ort` for the bench); changes point 1 of [ADR-0034](ADR-0034-voice-models.md) (Nemotron's threads)

## Context

The « Jarvis » classifier trained for openWakeWord (JAR-90) is tuned on one voice: with the human's personal verifier its recall is 0.13 on held-out synthetic voices, and the app runs it without that verifier, where it is weaker still (`models.lock`, `jarvis-wakeword`; [wakeword-data.md](../research/wakeword-data.md)). The delivery to the client is due in less than 24 hours.

Kobi, the earlier assistant on this machine, woke on its name in a continuous transcription (`kobi-app/src/ecoute.rs`, `mot_cle.rs`, KOB-132): Nemotron transcribed every utterance, and its `Ecouteur` found « Kobi » in the text. Jarvis already has every part of that chain: Nemotron on the listening thread ([ADR-0043](ADR-0043-listening-thread-recognizer-and-barge-in.md)), the `EchoFilter` (JAR-104), the call rule `Addressing` ported from Kobi (JAR-95), `listen.woke` and the listening states (EF-25, EF-28).

## Decision

The human's decision, taken on 2026-12-12 in the conversation, quoted as given:

> - Au repos, Jarvis transcrit en continu avec Nemotron, filtré par la détection de parole Silero. Il se réveille quand le nom apparaît dans la transcription et que la règle d'appel le confirme.
> - openWakeWord ne décide plus du réveil.
> - ENF-02 (moins de 3 % de processeur au repos) est un risque accepté : on mesurera après la livraison.
> - On ne fait aucune mesure au micro maintenant. Les preuves sont synthétiques et automatiques.

What it means in the code:

1. **At rest, every utterance is transcribed.** In the `Listen` mode, with `CoreSettings::wake_word` on, the listening thread feeds Nemotron from each speech start Silero finds, with the audio kept before it, until the utterance ends (`Hearing`, `Read::names`). Between utterances nothing is decoded.
2. **The name is read in the final text.** Each final text goes through the `EchoFilter` first (Jarvis saying his own name never wakes him), then through `Addressing::read`: a call sends `voice.wake`, then its request when it holds one (« Jarvis, quelle heure est-il ? »); a mention (« Jarvis a dit… ») or a doubt opens nothing; a text without a spelling of the name opens nothing. The spellings are `Addressing`'s (`j`/`dj` + `arv` + an ending of `NAME_ENDINGS`, and the half-heard ones only where a call stands); « J'arrive » is never the name. In a conversation, a call is also a `voice.wake`, which opens the listening window again (JAR-107), and its whole text is the request.
3. **openWakeWord is out of the wake path.** `SystemVoice` no longer loads it, the listening thread has no wake word port, and `ListeningParts` no longer carries one. Its code (`OpenWakeWord`, `WakeListener`, `WakeSensitivity`) stays in `jarvis-voice` for the bench and its tests; its models stay in `models.lock`. Removing them, and the ONNX Runtime the installer ships for them, is a follow-up.
4. **`wakeThreshold` has no effect.** It stays in `CoreSettings`, read and checked, so that a `config.toml` that holds it still loads ([data-and-config.md](../rules/data-and-config.md): a stored value Jarvis cannot read is an error); the settings screen no longer shows it, and the settings tool no longer offers it. `wakeWord` off now means: nothing is transcribed at rest, and only the shortcut and the HUD wake Jarvis.
5. **Nemotron is given `blank_penalty` = 2.0.** sherpa-onnx 2.0.3 applies it to a NeMo transducer such as Nemotron: `online-recognizer-transducer-nemo-impl.h` passes `config_.blank_penalty` to `OnlineTransducerGreedySearchNeMoDecoder`, whose `DecodeOne` subtracts it from the blank's logit before the greedy choice (`online-transducer-greedy-search-nemo-decoder.cc`, `if (blank_penalty > 0) { p_logit[blank_id] -= blank_penalty; }`). Kobi measured it on a synthetic corpus (KOB-132): without it its name was almost never written; at 2, 16 sentences of 18 found, no false alert over 4 min of meeting, and fewer words skipped (10 % → 4 % of word errors).
6. **Nemotron runs on 2 threads**, not 3. It now runs at rest on every utterance; Kobi measured its continuous transcription at 0.8 core with 2 threads against 1.6 with 4 (KOB-132), and JAR-85's bench gave a real-time factor of 0.91 with 2 threads under a load of 4 cores with the voice above it (0.82 with 3): still under real time.
7. **The shortcut stays** the fallback, as Kobi's did. The journey's microphone step still waits for one `listen.woke`; it now comes from the transcript, and the step can still be passed ([ADR-0072](ADR-0072-onboarding-journey.md), point 2).

## Consequences

- The wake works for any voice Nemotron transcribes, in French and English, with no model trained on the user, and a call carries its request in one breath.
- ENF-02 is at risk: at rest the recognizer decodes every utterance in the room (a television, a conversation). Accepted by the human; to be measured after the delivery.
- The wake comes when the utterance ends: the endpointer's 800 ms of silence plus Nemotron's last chunk, so a long sentence that ends with the name wakes Jarvis later than a wake word would. The measured delays are in [wake-by-transcript.md](../research/wake-by-transcript.md).
- Every utterance at rest is transcribed in memory; the text is never logged, as before (ENF-10).
- The proofs are synthetic: Jarvis's own voices (Kyutai's Pocket TTS predefined voices, Coqui CSS10) and the earlier synthetic wake word set of JAR-90, through the real Silero and Nemotron (`tests/wake_transcript_model.rs`). No measure on a microphone was made.

## Sources

- The human's decision, 2026-12-12 (quoted above).
- sherpa-onnx v2.0.3: [`online-recognizer-transducer-nemo-impl.h`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-recognizer-transducer-nemo-impl.h), [`online-transducer-greedy-search-nemo-decoder.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-transducer-greedy-search-nemo-decoder.cc), [`online-recognizer-impl.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-recognizer-impl.cc) (a transducer whose decoder has more than one output is the NeMo one); the Rust crate's `OnlineRecognizerConfig::blank_penalty` (`sherpa-onnx` 2.0.3, `src/online_asr.rs`).
- Kobi: `crates/kobi-app/src/interpellation.rs` (`BLANK_PENALTY`, `THREADS_STT`, KOB-132), `ecoute.rs`, `mot_cle.rs`.
