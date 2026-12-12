# The wake by the name in the transcript (JAR-91)

How Jarvis's wake on « Jarvis » was moved from openWakeWord to Nemotron's transcript, and how it is measured. The decision is [ADR-0080](../decisions/ADR-0080-wake-by-transcript.md); the numbers it sets are in [numbers.md](../rules/numbers.md).

## Where it comes from

Kobi, the earlier assistant on the human's machine, woke on its name in a continuous transcription with the same recognizer (`kobi-app/src/ecoute.rs`, `interpellation.rs`, `mot_cle.rs`). Its ticket KOB-132 measured, on a synthetic corpus of its voices:

- without `blank_penalty`, Nemotron almost never wrote « Kobi »: the name is short and the blank wins the greedy choice;
- with `blank_penalty` 2.0, 16 sentences of 18 were found, no false alert in 4 min of meeting audio, and the word error rate went from 10 % to 4 %;
- continuous transcription took 1.6 cores with 4 threads, 0.8 with 2, 0.45 with 1; 2 was kept.

sherpa-onnx 2.0.3 applies the setting to Nemotron, a NeMo transducer: `online-recognizer-transducer-nemo-impl.h` builds its greedy decoder with `config_.blank_penalty`, and `online-transducer-greedy-search-nemo-decoder.cc` subtracts it from the blank's logit before the argmax. The Rust crate exposes it as `OnlineRecognizerConfig::blank_penalty` (`src/online_asr.rs`); `jarvis-voice`'s `recognizer_config` sets it, and a unit test checks it (`nemotron_is_given_the_blank_penalty_that_lets_it_write_the_name`).

## The chain

At rest, in the `Listen` mode with `wakeWord` on, the listening thread feeds Nemotron from each speech start Silero finds, with the audio kept before it, to the end of the utterance (the `Endpointer`'s 800 ms). The final text goes through the `EchoFilter` (Jarvis's own voice is dropped), then `Addressing::read`, the call rule of JAR-95: a call sends `voice.wake` and its request, a mention or a text without the name opens nothing. The spellings of the name are `Addressing`'s: `j`/`dj` + `arv` + an ending of `NAME_ENDINGS` (Jarvis, Jarvisse, Jarvi, Jarviz, Jarvy, Jarvist, Jarves…), the other spellings Nemotron writes in French (`SPELLINGS`: Javis, J'avvis, Jardis), a `j'` read with the rest of the name (J'arvis, J'arvice, J'arviste), and the half-heard Charvis and Tavis only where a call stands. « J'arrive » and « Jervis » are never the name.

## How it is measured

Nothing is measured on a microphone yet (the human's decision, ADR-0080): the proofs are synthetic and automatic.

- Unit tests on a scripted recognizer: `service/hearing/tests.rs` (a call at rest, the name at the end, the name alone, a mention, a sentence without the name, « J'arrive », Jarvis's own voice, a call in a conversation) and `tests/service.rs` through the whole service.
- `tests/wake_transcript_model.rs`, ignored by default: the real Silero v6 and Nemotron (`blank_penalty` 2.0, 2 threads) on clips played into a file microphone at a sound card's pace, 5 s of silence after each. It reports the wake rate on calls, the false wakes on the other clips and the delay from the end of the clip to `voice.wake`; with `JARVIS_TEST_WAKE_HEARD=1` it plays them in a conversation instead and prints what Nemotron wrote for each, the source of new spellings.
- The clips: `scripts/wake-transcript/corpus.tsv` (81 sentences, French and English, calls at the head and the end, mentions, sentences without the name and near words: « J'arrive », Gervais, jardin, Travis, Marvin, nervous), spoken by Jarvis's own voices (Kyutai's Pocket TTS predefined voices estelle and azelma, the Coqui CSS10 voice) through `jarvis-bench tts`, and a sample of JAR-90's earlier synthetic English set (`clips.py gen`). No voice is cloned, no recording of a person is used, and no audio is committed.

## Results

The synthetic measure of the delivery (Nemotron with `blank_penalty` 2.0, Pocket TTS and Supertonic voices, run beside this change):

- French, clean audio: 60 % of calls woke Jarvis with the spellings of `NAME_ENDINGS` alone; with Nemotron's French spellings above, 80 % to 86 %, and 66 % over noise. Without `blank_penalty`, 74 % on the clean set against 86 % with it.
- No false wake on the 116 to 120 sentences without the name; « Jervis Bay » woke Jarvis in English while « jervis » was a spelling, so it is not one.

Also known:

- Kobi's figures above, on the same recognizer and machine.
- The delay to the wake is the endpointer's 800 ms after the last word plus Nemotron's last chunk (1.12 s at most): a name at the end of a long sentence wakes Jarvis later than a wake word would.
- ENF-02 (under 3 % of the processor at rest) is an accepted risk: Nemotron now decodes every utterance in the room. To be measured after the delivery.

## Open

- The miss rate and false wakes per hour on real speech, at the microphone (§6.1's < 5 % and < 1 per hour).
- The processor at rest with a television or a conversation in the room (ENF-02).
- openWakeWord's code, models and the ONNX Runtime the installer ships, now used by the bench only.
