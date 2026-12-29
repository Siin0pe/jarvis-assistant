# The wake by the name in the transcript (JAR-91)

How Jarvis wakes on « Jarvis » read in Nemotron's transcript, and how it is measured. The decisions are [ADR-0080](../decisions/ADR-0080-wake-by-transcript.md), [ADR-0094](../decisions/ADR-0094-name-boosted-and-heard.md), [ADR-0172](../decisions/ADR-0172-call-rule-by-punctuation.md) and [ADR-0174](../decisions/ADR-0174-remove-half-heard-name-lists.md); the numbers they set are in [numbers.md](../rules/numbers.md).

## `blank_penalty`

sherpa-onnx 2.0.3 applies the setting to Nemotron, a NeMo transducer: `online-recognizer-transducer-nemo-impl.h` builds its greedy decoder with `config_.blank_penalty`, and `online-transducer-greedy-search-nemo-decoder.cc` subtracts it from the blank's logit before the argmax. A short name outside the model's vocabulary is then written instead of lost to the blank. The Rust crate exposes it as `OnlineRecognizerConfig::blank_penalty` (`src/online_asr.rs`); `jarvis-voice`'s `recognizer_config` sets it to 2.0, and a unit test checks it (`nemotron_is_given_the_blank_penalty_that_lets_it_write_the_name`).

## The name as hotwords

sherpa-onnx 2.0.3's NeMo transducer reads hotwords in its beam search only (`modified_beam_search`, `online-recognizer-transducer-nemo-impl.h`): a context graph adds `hotwords_score` to each piece of a hotword the decoder writes and takes it back from one left unfinished (`online-transducer-modified-beam-search-nemo-decoder.cc`), and the beam decoder applies `blank_penalty` too. A hotword line that starts with `▁` and whose pieces are all in `tokens.txt` is taken as given (`EncodeHotwords`, `utils.cc`), so Nemotron, packaged without its BPE model, takes « Jarvis » as its own pieces: `▁Ja r v is`, `▁Ja r vi s` and `▁j ar v is`, every one boosted since the split the model prefers is not known without the BPE model. `name_boost::hotwords` keeps only the spellings whose pieces the table holds, and `recognizer_config` gives them with the `cjkchar` unit, 4 hypotheses and a score of 1.5 (sherpa-onnx's C API defaults); unit tests check the lines and the settings (`nemotron_searches_a_beam_that_favours_the_name`).

## The chain

At rest, in the `Listen` mode with `wakeWord` on, the listening thread feeds Nemotron from each speech start Silero finds, with the audio kept before it, to the end of the utterance (the `Endpointer`'s 800 ms). The final text goes through the `EchoFilter` (Jarvis's own voice is dropped), then `Addressing::read`, the call rule of JAR-95: the name is a call when punctuation sets it apart, after interjections or a comma on the left and before punctuation or the end on the right ([ADR-0172](../decisions/ADR-0172-call-rule-by-punctuation.md)); a call sends `voice.wake` and its request, anything else opens nothing. The spellings of the name are `Addressing`'s: `j`/`dj` + `arv` + an ending of `NAME_ENDINGS` (Jarvis, Jarvisse, Jarvi, Jarviz, Jarvy, Jarvist, Jarves…), the other spellings Nemotron writes in French (`SPELLINGS`: Javis, J'avvis, Jardis, Janvis), and a `j'` read with the rest of the name (J'arvis, J'arvice, J'arviste). A word heard with another first sound (« Travis », « Charvis ») or a short word glued before the name (« Heyjarvis ») is not the name (ADR-0174). « J'arrive », « Jervis », « Gervais » and « Davis » are not the name either.

## How it is measured

The proofs are synthetic and automatic; nothing is measured on a microphone (ADR-0080).

- Unit tests on a scripted recognizer: `service/hearing/tests.rs` (a call at rest, the name at the end, the name alone, a mention, a sentence without the name, « J'arrive », Jarvis's own voice, a call in a conversation), `tests/wake_address.rs` (the spellings) and `tests/service.rs` through the whole service.
- `tests/wake_transcript_model.rs`, ignored by default: the real Silero v6 and Nemotron (`blank_penalty` 2.0, 2 threads) on clips played into a file microphone at a sound card's pace, 5 s of silence after each. It reports the wake rate on calls, the false wakes on the other clips and the delay from the end of the clip to `voice.wake`; with `JARVIS_TEST_WAKE_HEARD=1` it plays them in a conversation and prints what Nemotron wrote for each, the source of new spellings.
- The clips: `scripts/wake-transcript/corpus.tsv` (81 sentences, French and English, calls at the head and the end, mentions, sentences without the name and near words: « J'arrive », Gervais, jardin, Travis, Marvin, nervous), spoken by synthetic voices (Pocket TTS predefined voices, Supertonic, Coqui CSS10) through `jarvis-bench tts`. No voice is cloned, no recording of a person is used, and no audio is committed.

## Results

Nemotron with `blank_penalty` 2.0, Pocket TTS and Supertonic voices:

| Set | Calls that wake Jarvis | False wakes |
|---|---|---|
| French, clean | 86 % (74 % without `blank_penalty`) | 0 |
| French, noise | 66 % | 0 |
| Sentences without the name | | 0 of 116 |

The French figures count the spellings of `SPELLINGS` and the `j'` read with the name: without them, 60 % of the clean French calls wake Jarvis.

The delay to the wake is the endpointer's 800 ms after the last word plus Nemotron's last chunk (1.12 s at most): a name at the end of a long sentence wakes Jarvis later than a wake word model would.

## The name boosted, with and without (JAR-618)

The boost of ADR-0094 is **kept**. Measured on 2026-12-28 and 2026-12-29 on free GitHub runners (4 vCPU): `corpus.tsv` spoken by the eight Pocket TTS voices of `models.lock` (4 French, told « Jarvisse », 4 English), 324 clips, clean only; « without » is `name_boost` off. Speech only, one pass each.

| | With the boost | Without |
|---|---|---|
| Calls that wake Jarvis, French | 29 of 80 | 19 of 80 |
| Calls that wake Jarvis, English | 54 of 64 | 53 of 64 |
| False wakes, on the 180 clips without a call | 0 | 0 |
| Word error rate of the calls, French | 43.6 % | 51.0 % |
| Word error rate of the calls, English | 9.3 % | 15.2 % |

Without the boost, 13 calls no longer wake Jarvis (11 French, 2 English) and 2 others do. The wakes come from `tests/wake_transcript_model.rs` ([run](https://github.com/Siin0pe/jarvis-assistant/actions/runs/52397313604); it fails its floor of 80 % of the calls either way). The error rates come from `jarvis-bench stt --unpaced`, with and without `--no-name-boost`, on the calls followed by 2 s of silence ([run](https://github.com/Siin0pe/jarvis-assistant/actions/runs/52456655896)), on clips spoken again for that run. These French voices are heard badly in both, so no figure here compares with the table above, whose voices differ.

## Open

- The call rule by punctuation ([ADR-0172](../decisions/ADR-0172-call-rule-by-punctuation.md)): the same transcripts read by the previous and the new rule — `jarvis-bench recordings` on the user's recordings (counts only) and `tests/wake_transcript_model.rs` on `scripts/wake-transcript/corpus.tsv`, with `JARVIS_TEST_WAKE_HEARD=1` — must give no fewer wakes on calls and no more false wakes; the bench's traps are compared clip by clip with `main`'s classification. Expected losses: calls after the name without punctuation (« Jarvis quelle heure… », « Travis quelle heure… »), « Merci Jarvis », « Est-ce que Jarvis, … ».
- The miss rate and false wakes per hour on real speech, at the microphone (§6.1's < 5 % and < 1 per hour).
- The name boosted (ADR-0094), past the clean measure above: the same corpus in noise, the real-time factor with 2 threads under load on the reference machine, then `NAME_BOOST_SCORE` at 1, 2 and 3 beside 1.5 if the false wakes allow it.
- The name without the half-heard sound lists (ADR-0174): `jarvis-bench recordings` on the user's recordings (counts only) and `tests/wake_transcript_model.rs` on `scripts/wake-transcript/corpus.tsv` must give no fewer wakes on calls and no more false wakes than after JAR-733. If `NAME_BOOST_SCORE` 1.5 loses, try 2 then 3 and keep the first that holds, word error rate and real time compared; otherwise keep the counts.
- The processor at rest with a television or a conversation in the room (ENF-02, an accepted risk).
