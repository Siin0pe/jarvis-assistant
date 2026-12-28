# ADR-0094: « Jarvis » is boosted in Nemotron's beam search, and heard with another first sound where a call stands

- Status: Proposed; the call rule of point 3 amended by [ADR-0172](ADR-0172-call-rule-by-punctuation.md), and its sound lists superseded by [ADR-0174](ADR-0174-remove-half-heard-name-lists.md)
- Date: 2026-12-14
- Ticket: JAR-385
- Supersedes: the greedy search of point 5 of [ADR-0080](ADR-0080-wake-by-transcript.md) and its half-heard spellings of point 2 (a fixed list, a comma after them). `blank_penalty` 2.0 and the rest of ADR-0080 stand.

## Context

« Jarvis » is outside Nemotron's vocabulary: its greedy search often writes a nearer word, « Travis », « Jarvi », or nothing, and the call rule then finds no name. A transcript of « Jarvis, quelle heure est-il » reads « Travis qu'elle aurait-il »: a sound changed at the start of the name, and the comma lost.

sherpa-onnx 2.0.3 can push a transducer toward given words (hotwords): a context graph adds a score to each of their pieces as the decoder writes them, and takes it back from a word left unfinished. Its NeMo transducer reads hotwords in the beam search only (`modified_beam_search`); its greedy decoder has no context graph.

## Decision

1. **Nemotron searches a beam that favours the name.** When `TransducerSettings::name_boost` is on (`NEMOTRON`), the recognizer uses `modified_beam_search` with 4 hypotheses (`BEAM_PATHS`, sherpa-onnx's C API default) and « Jarvis » as hotwords, scored 1.5 per piece (`NAME_BOOST_SCORE`, the same default). The beam decoder applies `blank_penalty` as the greedy one does (`online-transducer-modified-beam-search-nemo-decoder.cc`).
2. **The hotwords are the model's own pieces.** `name_boost::hotwords` writes each spelling as pieces of `tokens.txt` (`▁Ja r v is`, `▁Ja r vi s`, `▁j ar v is`), keeps only those whose pieces the table holds, and gives them in `hotwords_buf` with the `cjkchar` unit. sherpa-onnx takes a line that starts with `▁` and whose pieces are all in the table as given (`EncodeHotwords`, `utils.cc`), so no BPE model is needed; a `bpe` unit without one would refuse the whole list. A model whose table lacks every spelling keeps the greedy search, without hotwords.
3. **A name heard with another first sound counts where a call stands.** `Addressing` reads as the name a word that sounds like it: a first sound of `HEARD_ONSETS` (`tch`, `ch`, `sh`, `tr`, `dr`, `t`, `g`, `z`, `p`), `a`, an optional `r`, `v` and an ending of `NAME_ENDINGS` (« Travis », « Tavis », « Charvis », « Garvis », « Parvis », « Chavez »), first in its sentence after interjections only, and followed by a comma or by a word of `REQUEST_OPENERS`, a question word or an order (« Travis qu'elle aurait-il », « Travis what time is it »). A word of that shape said alone, the whole text, is a call when its first sound is one of `HEARD_ALONE_ONSETS` (`tch`, `ch`, `sh`, `p`), the way the recognizer writes the name said alone, and so is a copy of the name's short take (`ShortWord::Name`) read that way. With `t`, `tr`, `dr`, `g` or `z` it stays a doubt: « Travis » said alone is a first name, and the trap of a real first name said alone woke Jarvis with those sounds. On the bench (`jarvis-bench recordings`, session 1, light model, counts only), without the said-alone reading: the name alone wakes Jarvis at rest 36 times out of 84, traps with no call 2 out of 27, names in a row 1 extra wake out of 84; with it: 39 out of 84, 2 out of 27, and 3 extra wakes out of 84. The user accepts the 2 extra wakes for the 3 names heard. The `p` onset, the `ez` ending and the spelling « Janvis » come from the bench on the user's recordings (`jarvis-bench recordings`), kept because the traps' and the series' wakes did not rise. The vowel stays `a` and a lone `d` is no first sound: « Gervais », « Jervis », « J'arrive » and « Davis » are never the name, and « Travis called last night » or « J'ai vu Travis, il va bien » open nothing.
4. **The bench compares both searches**: `jarvis-bench stt --no-name-boost` decodes greedily, without hotwords.

## Consequences

- The name is more often written « Jarvis », and a « Travis » before a request still wakes Jarvis.
- Someone in the room named Travis, called with a comma (« Travis, tu viens ? »), wakes Jarvis: the cost of hearing the name with its first sound changed.
- A lone « Charvis », « Chavez » or « Parvis », the whole utterance, wakes Jarvis at rest; in a series of names, an echo of the name can wake him once more.
- The beam search runs the decoder and the joiner for 4 hypotheses instead of one; the encoder, by far the largest part of the model, runs once. Its cost at rest (ENF-02) and its effect on the false wakes and on the word error rate are not measured: no bench runs on the reference machine for this decision. The proofs are unit tests on transcripts and on the recognizer's settings.
- The measure to make, on the synthetic corpus of [wake-by-transcript.md](../research/wake-by-transcript.md): the wake rate on calls, the false wakes and the real-time factor, with and without `name_boost`.

## Sources

- sherpa-onnx v2.0.3: [`online-recognizer-transducer-nemo-impl.h`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-recognizer-transducer-nemo-impl.h) (hotwords read in the `modified_beam_search` branch only, `InitHotwordsFromBufStr`), [`online-transducer-modified-beam-search-nemo-decoder.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-transducer-modified-beam-search-nemo-decoder.cc) (the context graph's score, `blank_penalty`), [`online-transducer-greedy-search-nemo-decoder.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/online-transducer-greedy-search-nemo-decoder.cc) (no context graph), [`utils.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/csrc/utils.cc) (`EncodeHotwords`: pretokenized lines, the `bpe` check), [`c-api.cc`](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/c-api/c-api.cc) (defaults: `max_active_paths` 4, `hotwords_score` 1.5, `modeling_unit` `cjkchar`).
- Nemotron 3.5 ASR Streaming's `tokens.txt` as sherpa-onnx packages it: `▁Ja`, `▁j`, `ar`, `r`, `v`, `vi`, `is`, `s` are pieces of its table.
