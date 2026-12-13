# ADR-0090: Speech recognition transcribes in the language of the settings, never a guessed one

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-379
- Supersedes: the language of point 1 of [ADR-0034](ADR-0034-voice-models.md) (« no language forced (`lang: None`) », « the language of a final text is found in its text »). The rest of ADR-0034 stands.

## Context

Nemotron 3.5 ASR Streaming knows more languages than the two Jarvis speaks. Left to guess (sherpa-onnx's stream option `language` set to `auto`), it writes a short word said alone in whichever language it hears: « stop » can come out as a Russian word, in Cyrillic. The text then matches no short answer, so a « stop » does not stop Jarvis, and the turn's language read from the text is the user's only by chance. A lone word gives the model too little to tell the language, and so does a trigram detector (whatlang) on the text.

The user chooses Jarvis's language in the settings (`CoreSettings::language`, French or English, EF-03).

## Decision

1. The recognizer transcribes in the language of the settings: the listening thread gives it to the engine (`SttEngine::set_language`), which sets the stream option `language` to `fr` or `en`, for the stream under way and every next one, short takes included. A change of the setting reaches the engine at once.
2. Every `voice.final` carries the language of the settings. No language is read from the text, and the language tag the model writes decides nothing; the `whatlang` dependency goes.
3. `TransducerSettings::lang` stays, `None` by default, for the bench, which compares the model's guess with a forced language.

## Consequences

- A short word (« stop », « non », « ok ») is written in the user's language, so the short answers and the direct commands read it.
- A request said in the other language is transcribed as if it were in the language of the settings, and badly: the user who speaks to Jarvis in English sets English. ADR-0034 records that cost: English requests decoded as French when French is forced.
- One dependency fewer in `jarvis-voice`.

## Sources

- sherpa-onnx 2.0.3, `OnlineStream::set_option` (`sherpa-onnx/src/online_asr.rs`), the stream option `language` of its Nemotron transducer (`auto`, or a language code).
- [ADR-0034](ADR-0034-voice-models.md), point 1, and [research/stt-bench.md](../research/stt-bench.md).
