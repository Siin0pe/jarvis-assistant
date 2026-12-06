# An English voice without a GPL phonemizer (JAR-123)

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
| **Kokoro 82M v1.0** ([hexgrad](https://huggingface.co/hexgrad/Kokoro-82M)), 54 voices | Misaki's phonemes | Apache-2.0 ✅ (voices included) | 114 MB int8 | Kokoro model, lexicon ✅ | **measured** |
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
