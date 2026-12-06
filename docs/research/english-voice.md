# An English voice without a GPL phonemizer (JAR-123)

> **Superseded** on 6 December 2026: the human chose Kyutai's Pocket TTS for French and English ([voice-pocket.md](voice-pocket.md), [ADR-0042](../decisions/ADR-0042-pocket-tts-voices.md)). Kokoro, below, was rejected after listening.

Follows JAR-86 ([ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md)): on 6 December 2026 the human set Supertonic 3 aside for now and asked for another English voice. Constraints: neither espeak-ng nor `piper-phonemize` (GPL-3.0), no non-commercial license, nothing `deny.toml` refuses; Pocket TTS is too slow (JAR-86). Numbers measured on the i5-3470 are estimates for larger machines, not thresholds (decided by the human, 6 December 2026).

## What sherpa-onnx 2.0.3 can read without espeak-ng

sherpa-onnx 2.0.0 removed espeak-ng and `piper-phonemize` (#4055). Its sources at `v2.0.3` (`sherpa-onnx/csrc/offline-tts-*-impl.h`) leave three ways to turn English text into what a model reads:

- **Characters**: a VITS model whose metadata says `frontend = characters` (Coqui's CSS10 voices, Meta's MMS voices).
- **A lexicon**: `word phone phone …` lines, looked up word by word, longest phrase first. Kokoro, Kitten, Matcha and Piper-style VITS models take one (`lexicon`, several files joined by commas). **A word that is not in the lexicon is skipped, silently** (`OOV word skipped`, logged at debug level only); a hyphenated word is looked up part by part. Nothing guesses its pronunciation.
- **Phonemes from the caller**: `GenerationConfig::phoneme_codepoints` (Piper, icefall, Matcha) or `GenerationConfig::tokens` (Kokoro), so a front end in Jarvis could compute them itself.

So every phoneme model needs a lexicon whose phones are the ones it was trained on, and whose license Jarvis can ship.

## The lexicons

| Lexicon | Phones | Words | How it was made | License |
|---|---|---|---|---|
| Misaki's `us_gold.json` + `us_silver.json`, shipped as `lexicon-us-en.txt` in sherpa-onnx's Kokoro v1.0 archives | Misaki's (Kokoro v1.0, single-letter diphthongs `A` `I` `O` `W` `Y`) | 178,401 | Hand-checked (gold) and generated (silver) dictionaries of [Misaki](https://github.com/hexgrad/misaki), Kokoro's own front end; `scripts/kokoro/v1.0/generate_lexicon_en.py` only reformats them | Apache-2.0 (Misaki's repository) ✅ |
| sherpa-onnx's `lexicon-en-us.txt` (tts-models release, October 2026) | espeak-ng's IPA (Piper, Kitten, Matcha, icefall, Kokoro v0.19) | 167,907 words + 690 phrases | Every word of CMUdict, espeak-ng's own `en_list` and Misaki's lists, **phonemized with `piper_phonemize`, that is espeak-ng** (`scripts/piper/en/generate-lexicon-en.py`) | none stated; output of espeak-ng, including its GPL-3.0 dictionary `en_list` ⚠️ |

The second one is what makes Piper, Kitten and Matcha speak English in sherpa-onnx 2.0: it is espeak-ng run once, ahead of time. Jarvis would not link GPL code, but it would ship pronunciations generated from espeak-ng's GPL dictionary, with no license of their own. Whether that is acceptable is the human's call; this bench does not rely on it.

Misaki's lexicon has **no inflected forms**: Misaki derives `-s`, `-'s`, `-es`, `-ies`, `-ed` and `-ing` in code (`misaki/en.py`, `stem_s`, `stem_ed`, `stem_ing`), and asks a neural model for the other unknown words (`FallbackNetwork`: [`PeterReid/graphemes_to_phonemes_en_us`](https://huggingface.co/PeterReid/graphemes_to_phonemes_en_us), a BART model, Apache-2.0). sherpa-onnx does neither: in the bench's 10 English answers it skips 7 of 204 words (`degrees` twice, `skies`, `minutes` twice, `Tomorrow's`, `Claire`), and « Jarvis » itself is not in the lexicon.

## Inventory

Weights checked on their model card or repository, on 6 December 2026; sizes of the sherpa-onnx archives.

| Voice | Reads | License of the weights | Size | sherpa-onnx 2.0.3 | Verdict |
|---|---|---|---|---|---|
| **Kokoro-7M-Distill** ([oddadmix](https://huggingface.co/oddadmix/Kokoro-7M-Distill), sherpa-onnx bundle by [marwanelamami](https://huggingface.co/marwanelamami/kokoro-7m-distill-sherpa-onnx)) | Misaki's phonemes | Apache-2.0 ✅ (the bundle states none; it converts the Apache-2.0 model and ships Misaki's lexicon) | 8.7 MB int8, 30.6 MB fp32 | Kokoro model, lexicon ✅ | **measured** |
| **Kokoro 82M v1.0** ([hexgrad](https://huggingface.co/hexgrad/Kokoro-82M)), 54 voices | Misaki's phonemes | Apache-2.0 ✅ (voices included) | 114 MB int8 | Kokoro model, lexicon ✅ | measured: too slow |
| Kitten TTS v0.8 nano / micro / mini ([KittenML](https://huggingface.co/KittenML/kitten-tts-nano-0.8-int8)) | espeak-ng's IPA | Apache-2.0 ✅ | 29 / 42 / 64 MB | Kitten model, lexicon ✅ | not measured: only the espeak-ng-generated lexicon fits it ⚠️ |
| Piper English voices (`vits-piper-en_US-*`) | espeak-ng's IPA | per voice (MIT, CC0, CC-BY…), from their datasets | 19–124 MB | VITS, lexicon ✅ | not measured: same lexicon ⚠️; JAR-100 measured Piper (429 ms first sound at rest) |
| Matcha icefall LJSpeech, VITS icefall LJSpeech | espeak-ng's IPA | Apache-2.0 (icefall); LJSpeech is public domain | 30–73 MB | ✅ with that lexicon | not measured: same lexicon ⚠️ |
| VITS « inflect » nano / micro v2 | espeak-ng's IPA (trained with `phonemizer`) | to check | 21 / 40 MB | ✅ with that lexicon | not measured: same lexicon ⚠️ |
| Kokoro v0.19 | espeak-ng's IPA | Apache-2.0 | 98 MB int8 | ✅ with that lexicon | superseded by v1.0 |
| VITS LJSpeech (characters, `vits-ljs`) | characters | none stated | — | ✅ | rejected by JAR-86: real-time factor 1.7 to 2.2 under load |
| Meta MMS English (`mms-tts-eng`) | characters | CC-BY-NC-4.0 | — | ✅ | refused: non-commercial |
| ZipVoice distill (zh-en) | espeak-ng's IPA for English, voice cloning from a reference recording | Apache-2.0 (its repository); trained on Emilia, whose card is gated and was not read | 104 MB int8 | ✅ with that lexicon | not measured: same lexicon ⚠️, and a flow-matching model of Pocket TTS's kind |
| Supertonic 3 | characters | OpenRAIL-M | — | ✅ | set aside by the human (6 December 2026) |
| Pocket TTS | SentencePiece | CC-BY-4.0 (model card) | — | ✅ | rejected by JAR-86: slower than real time |

`deny.toml` lists the licenses of crates; model files are outside it, so each license above was read at its source and held to the same rules (no non-commercial, no GPL).

The Kokoro models are the only phoneme voices whose lexicon is free of espeak-ng: Misaki is Kokoro's own front end.

## Measures

`jarvis-bench tts --engine kokoro` (this change), the 10 English answers of JAR-86 (`corpus/tts/answers.jsonl`, lines 10–19), 2 threads, `min_sentence_chars` 0, then Parakeet TDT v3 on the WAV files (16 kHz, as JAR-86). Each run took the bench lock.

**The machine was not at rest**: other workers kept it at 100 % CPU (load average 10 to 16) during every run. To place the numbers, Coqui's French voice was run again in the same conditions: 380 / 776 ms of first sound (median / p90), against 102 / 536 ms at rest and 377 / 1,095 ms under `stress-ng --cpu 4` in JAR-86. So the « rest » column below is about JAR-86's equal-priority load, and the loaded columns add `stress-ng` on top of it. All are estimates for larger machines.

| Voice | Load | First sound median / p90 | Real-time factor | Gaps > 50 ms (of 16) | RAM peak | WER |
|---|---|---|---|---|---|---|
| Kokoro-7M int8, Misaki + suffixes | ambient | 450 / 1,317 ms | 0.33 | 1 | 215 MiB | 0.5 % |
| Kokoro-7M int8, Misaki alone | ambient | 318 / 1,119 ms | 0.31 | 2 | 214 MiB | 3.9 % |
| Kokoro-7M int8, Misaki + suffixes | + `stress-ng --cpu 4` | 897 / 2,124 ms | 0.60 | 8 | 215 MiB | — |
| Kokoro-7M int8, Misaki + suffixes | + `nice -n 10 stress-ng --cpu 4` | 715 / 1,365 ms | 0.42 | 6 | 215 MiB | 1.5 % |
| **Kokoro-7M fp32, Misaki + suffixes** | ambient | **313 / 1,022 ms** | **0.26** | **0** | 233 MiB | **0.5 %** |
| Kokoro 82M int8 (`af_heart`), Misaki + suffixes | ambient, and a build of this worktree | 8,588 / 20,765 ms | 6.67 | 16 | 447 MiB | 1.5 % |

- « Suffixes »: a second lexicon (`--lexicon`) with the 4 inflected words of the answers Misaki's lexicon lacks, derived by Misaki's own rules (`stem_s`): what a front end in Jarvis would add. Without it sherpa-onnx skips them, and the WER is 3.9 % (« twelve in London », « about 25 at this time of day »). The one error left is « Claire », a name missing from the lexicon.
- Kokoro 82M is 20 times slower than the 7M distill on this CPU: rejected for the reference machine, whatever the load.
- fp32 is faster than int8 here: the i5-3470 has no AVX2 nor VNNI, and dynamic int8 quantization adds conversions. 30.6 MB against 8.7 MB.
- Coqui's French voice in the same conditions: 380 / 776 ms, real-time factor 0.27. Kokoro-7M fp32 is in the same range.

Reports, WAV files and transcripts: outside the repository, on the reference machine, in `jarvis-bench/reports/jar-123/` (`campaign.log` lists every run with its load).

## Proposal, for the human

**Kokoro-7M-Distill fp32, voice `af_msa`, through sherpa-onnx's Kokoro model, with Misaki's lexicon.** Apache-2.0 weights and lexicon, 30.6 MB, no espeak-ng anywhere, a first sound and a real-time factor close to the French voice's, and Parakeet heard 204 of 205 words.

What it needs, and its risks:

1. **A front end in Jarvis, before sherpa-onnx**: Misaki's suffix rules (`-s`, `-'s`, `-es`, `-ies`, `-ed`, `-ing`, a few dozen lines of `misaki/en.py`, Apache-2.0), entries for « Jarvis » and the words Jarvis says often, and letters spelled for acronyms (Misaki's `get_NNP`). Either as an extra lexicon generated at build time from the words seen, or as phonemes given to sherpa-onnx through `GenerationConfig::tokens`. A word still unknown is skipped: Misaki's neural fallback ([`PeterReid/graphemes_to_phonemes_en_us`](https://huggingface.co/PeterReid/graphemes_to_phonemes_en_us), Apache-2.0) would need an ONNX export: a lead, not measured.
2. **One voice**, American English, female (`af_msa`, the pack the distill was trained on: Kokoro's other packs degrade it, per its model card).
3. **A young model from one author** (published in 2026), and its sherpa-onnx bundle is a third party's, with no license file: Jarvis would convert it itself with sherpa-onnx's `scripts/kokoro/7m-distill/` (Apache-2.0), or pin the bundle's files by SHA-256 in `models.lock`. The bundle's README says sherpa-onnx cannot reach its lexicon for this model: true of 1.x, not of 2.0.3, as these measures show.

Other choices: Supertonic 3 (set aside), or Piper or Kitten through sherpa-onnx's espeak-generated `lexicon-en-us.txt`, if the human accepts its provenance.

Once the human agrees: the `[models.voice]` English entry in `models.lock` and an ADR that completes ADR-0032 (JAR-123).
