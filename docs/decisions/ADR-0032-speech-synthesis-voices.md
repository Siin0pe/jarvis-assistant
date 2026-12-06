# ADR-0032: Speech synthesis without a GPL phonemizer: Coqui VITS CSS10 for French, the English voice open

- Status: Superseded by [ADR-0042](ADR-0042-pocket-tts-voices.md)
- Date: 2026-12-06
- Tickets: JAR-86 (bench), JAR-99 (the engine adapter)
- Departs from: spec §6.1, « Piper through sherpa-onnx for synthesis »

## Context

Spec §6.1 names Piper for speech synthesis. sherpa-onnx 2.0 removed espeak-ng, so a Piper voice needs `piper-phonemize`, GPL-3.0-or-later (JAR-100). On 5 December 2026 the human decided: no GPL phonemizer, neither espeak-ng nor `piper-phonemize`; Kyutai's Pocket TTS is the first candidate, and Piper, measured outside the repository, is only a reference point.

JAR-86 measured the voices sherpa-onnx 2.0.3 can run without a phonemizer, behind `jarvis-voice`'s `TtsEngine` trait and its sentence queue `Speaker`, with `jarvis-bench tts`. The bench speaks 10 French and 10 English answers of 1 to 4 sentences, sentence by sentence as the core sends them, plays them at real time on a silent output, and measures the first sound (from the first sentence given to the first sample played), the gaps between sentences, the real-time factor, CPU and memory. Reference machine: Intel i5-3470, 4 cores, AVX without AVX2, no other load. Three loads: at rest, `stress-ng --cpu 4` at the bench's priority, and `nice -n 10 stress-ng --cpu 4` with the bench at nice 0, which is what voice threads given a higher priority than other programs would see. The speech of each voice was then transcribed by Parakeet TDT v3 (JAR-85's bench) for a word error rate (WER).

Piper's reference, measured in JAR-100 on the same machine: first sound 429 ms median at rest, 857 ms under `stress-ng --cpu 4`.

Results with 2 threads, `min_sentence_chars` 0 (first sound median / 90th percentile; gaps: transitions between sentences longer than 50 ms, out of 16):

| Voice | Language | At rest | `stress-ng --cpu 4` | Same, niced 10 | Real-time factor at rest | WER |
|---|---|---|---|---|---|---|
| Coqui VITS CSS10 | fr | 102 / 536 ms, 0 gaps | 377 / 1,095 ms, 3 gaps | 145 / 601 ms, 1 gap | 0.13 | 7.0 % |
| Supertonic 3, 5 steps | fr | 1,000 / 2,643 ms, 7 gaps | 3,074 / 7,029 ms | 1,218 / 3,080 ms, 7 gaps | 0.49 | 9.2 % |
| Supertonic 3, 5 steps | en | 1,058 / 2,352 ms, 6 gaps | 2,724 / 5,014 ms | 1,288 / 2,690 ms, 8 gaps | 0.50 | 3.4 % |
| Supertonic 3, 4 steps | fr / en | 936 / 838 ms | — | 1,331 / 993 ms | 0.44 | 16.7 / 10.7 % |
| Supertonic 3, 2 steps | fr / en | 462 / 536 ms, 0 gaps | 1,365 / 1,294 ms | — / 515 ms, 0 gaps | 0.24–0.28 | 52.6 / 51.7 % |
| Pocket TTS int8, 5 steps | en | 768 / 3,332 ms, 10 gaps | 1,661 / 7,532 ms | — | 1.21 | 21.5 % |
| VITS LJSpeech | en | 630 / 3,886 ms, 9 gaps | 1,583 / 8,026 ms | — | 0.83 | — |

- **Pocket TTS** is slower than real time on this machine with 1, 2 or 3 threads (real-time factor 1.2 to 2.6), so a long sentence is followed by silence. sherpa-onnx reads its reference voice again for every sentence (about 0.7 s) and decodes the audio only once the whole sentence is generated. Its sherpa-onnx archive speaks English only; Kyutai's French 24-layer export loads but gives about 4 ms of audio per character, unintelligible, at a real-time factor of 7.
- **Supertonic 3** reads characters in 31 languages. Its speed depends on its denoising steps, and so does its speech: 2 steps, the only setting near Piper's speed, loses half the words, and 4 steps a sixth of the French ones. At 5 steps it is understood, but its first sound is about 1 s at rest and 1.2 to 1.3 s under the niced load, with frequent gaps. ENF-01 gives the whole chain 1.5 s median until the first word is heard, model included: that leaves no room for the language model. Its weights are under OpenRAIL-M, a license with use restrictions; its repository was archived on 9 September 2026.
- **Coqui VITS CSS10** (French) reads characters, needs no lexicon and runs 4 times faster than Piper's reference at rest; with the voice threads above other programs, the load costs it about 40 ms. It has a single voice, the reader of the CSS10 French corpus. Weights BSD-3-Clause (model card); corpus Apache-2.0 (its repository), read from LibriVox recordings.
- **VITS LJSpeech** (English) is slower than real time under load (real-time factor 1.7 to 2.2). Its weights' source repository states no license.
- Excluded without measure: Meta's MMS French voice (CC-BY-NC-4.0), Kokoro (French needs espeak-ng in sherpa-onnx 2.0), the Coqui LJSpeech archive (it ships espeak-ng data), Kyutai's `expresso` and `ears` reference voices (CC-BY-NC).

`min_sentence_chars` holds a sentence shorter than it until the next one of its turn. Measured with Supertonic 2 steps and 2 threads, joining short sentences adds 500 to 700 ms of first sound at rest (20: 1,102 / 934 ms; 40: 1,253 / 1,083 ms; 60: 1,381 / 1,277 ms, French / English) and removes the gaps under load (20: at most 1 out of 10). The corpus's answers often open with « Oui. » or « Okay. ».

## Decision (proposed)

1. **French: Coqui VITS CSS10**, through sherpa-onnx's VITS model, 2 threads. It is the only voice measured that keeps the first sound under Piper's reference, at rest and under load, and stays intelligible. Added to `models.lock` as `vits-coqui-fr-css10`.
2. **English: open.** No voice without a GPL phonemizer is both fast and intelligible on the reference machine. Supertonic 3 at 5 steps is the best measured (WER 3.4 %, about 1 s of first sound at rest) if the human accepts its OpenRAIL-M weights and the ENF-01 risk; it is in `models.lock` as `supertonic-3-int8`. The human decides between it, an English voice still to find (a VITS model trained on a public domain corpus, read by characters or through a lexicon under a free license), and French only for now.
3. **`min_sentence_chars` = 0**: a short sentence is spoken at once. ENF-01 weighs on the first sound, and with Coqui's voice the gaps it would remove are rare (at most 1 out of 16, under 100 ms with the voice threads niced above the load).
4. **The voice threads run above other programs**: JAR-99 raises the synthesis and playback threads' priority. Under the same load at equal priority Coqui's first sound is 2.6 times longer (377 ms against 145 ms).
5. **Two threads** for the engine: one thread is up to 1.5 times slower; Supertonic is no faster with three on 4 cores, and a third thread leaves less room for recognition.

## Consequences

- JAR-99 builds the production adapter of the `TtsEngine` port on sherpa-onnx's VITS model, with one voice per language. `jarvis-bench`'s adapter (`tts/sherpa.rs`) shows the configuration and the checks it needs: the NUL in the text, which panics sherpa-onnx's Rust API, and the speaker id.
- French has a single voice; another one needs another trained model.
- Spec §6.1 names Piper: once accepted, this ADR replaces that line, and the specification should say so.
- The listening samples are kept outside the repository, on the reference machine, in `jarvis-bench/reports/jar-86/` (`README.md` lists them).

## Sources

- JAR-86 (Linear), the human's decision of 5 December 2026; JAR-100 for Piper's reference; JAR-85 for Parakeet.
- sherpa-onnx 2.0.3 sources: `offline-tts-pocket-impl.h`, `offline-tts-supertonic-impl.h`, `offline-tts-vits-impl.h`.
- [Coqui VITS CSS10 French model card](https://huggingface.co/neongeckocom/tts-vits-css10-fr), [CSS10](https://github.com/Kyubyong/css10), [Supertonic 3](https://huggingface.co/Supertone/supertonic-3), [Pocket TTS](https://huggingface.co/kyutai/pocket-tts), [Kyutai's reference voices](https://huggingface.co/kyutai/tts-voices).
