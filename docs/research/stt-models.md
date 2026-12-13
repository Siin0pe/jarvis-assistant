# Recognition models to choose from (JAR-419)

Measured on 2026-12-14. The decision is [ADR-0100](../decisions/ADR-0100-recognition-model-choice-and-second-pass.md); this page holds the candidates and the numbers.

## Candidates

Searched among the models sherpa-onnx 2.0.3 reads (its `asr-models` release and the exports on Hugging Face), for French and English, on the processor alone, under a license that allows any use.

| Model | Kind | Languages | License | Download | Kept |
|---|---|---|---|--:|---|
| Nemotron 3.5 ASR Streaming 0.6B, 1.12 s, int8 | streaming transducer | 25, French and English among them | OpenMDW-1.1 | 475 MB | light, and the stream of all three |
| Nemotron 3.5 ASR Streaming 0.6B, 1.12 s, fp32 (csukuangfj2's export) | streaming transducer | the same | OpenMDW-1.1 | 2.6 GB | no: no gain over int8 |
| Canary 180M Flash, int8 | offline encoder-decoder, told the language | en, es, de, fr | CC-BY-4.0 | 154 MB | medium's second pass |
| Parakeet TDT 0.6B v3, int8 | offline transducer, finds the language | 25 European | CC-BY-4.0 | 487 MB | heavy's second pass |
| Nemotron's 80 to 560 ms chunks | streaming transducer | the same | OpenMDW-1.1 | 475 MB | no: shorter chunks see less context |
| Streaming Zipformer French (2023), Kroko French | streaming transducer | French only | Apache-2.0 / not checked | | no: one language |
| NeMo streaming FastConformer, Parakeet unified streaming | streaming | English only | CC-BY-4.0 | | no: one language |
| Voxtral Mini 4B Realtime, Kyutai STT 1B | streaming | French and English | Apache-2.0 / CC-BY-4.0 | | no: not read by sherpa-onnx, and too heavy for two threads |

No other streaming model sherpa-onnx reads speaks both languages: a more accurate model is an offline one, given each request's audio once the stream has ended it.

## Method

- AMD Ryzen 5 5500X3D, Windows 11, 2 inference threads, Jarvis closed; other processes ran on the machine meanwhile, so the real-time factors are upper bounds.
- sherpa-onnx 2.0.4 (Python), the same library as Jarvis's 2.0.3 for these models.
- FLEURS `dev` (Google, CC-BY-4.0): the first 100 French sentences by file name (968 s) and the first 40 English ones (340 s), read sentences, 16 kHz.
- The stream fed in 20 ms pieces with 1.5 s of silence after each sentence, the language option set, `blank_penalty` 2.0, as in Jarvis. An offline model is given each sentence whole.
- WER with jiwer on the text in lower case, without punctuation. RTF is the compute time over the audio's length.

## Measures

| Model | French WER | English WER | RTF (2 threads) | Peak memory |
|---|--:|--:|--:|--:|
| Nemotron int8, greedy | 10.7 % | 9.2 % | 0.21 | |
| Nemotron int8, beam search, 4 paths | 10.1 % | 7.9 % (20 sentences) | 0.25 to 0.31 | |
| Nemotron int8, beam search, 8 paths | 10.1 % | | 0.31 | |
| Nemotron fp32, beam search, 4 paths | 10.3 % | 8.6 % (20 sentences) | 0.34 | |
| Canary 180M Flash int8, whole sentence | 7.6 % | 5.2 % | 0.15 | 0.57 GB |
| Parakeet TDT 0.6B v3 int8, whole sentence | 7.3 % | 4.5 % | 0.11 | 0.99 GB |

- Neither the beam search nor the full-precision export moves Nemotron much: about half a point at best, within the noise of 100 sentences.
- The two offline models make a third fewer errors than Nemotron in both languages. Their RTF adds to the stream's only for a request, once it has ended, and only with the medium or heavy model.
- The longest sentence took Parakeet 2.1 s and Canary 3.7 s, both past 20 s of audio; Jarvis gives the second pass 8 s at most ([ADR-0100](../decisions/ADR-0100-recognition-model-choice-and-second-pass.md)).

## Acceptance data

The acceptance test's log and database held one wake and one spoken turn, correctly transcribed, and no « stop »: too little to judge a threshold, so none was changed.
