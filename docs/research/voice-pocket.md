# Pocket TTS for Jarvis's voices (JAR-123)

On 6 December 2026 the human listened to the voices measured by JAR-86 and JAR-123 and rejected Coqui VITS CSS10, Supertonic 3 and Kokoro. He chose Kyutai's Pocket TTS, as Kyutai publishes it:

- French: model `french`, predefined voice `estelle`.
- English: model `english`, predefined voice `azelma`, the voice whose pitch is closest to estelle's (219 Hz against 229 Hz).
- int8 (`quantize=True`).

His measures on his tower (Ryzen 5 5500X3D, 4 threads): WER 3.1 % in int8 against 4.7 % in fp32 (Parakeet, 12 sentences × 2), real-time factor about 0.27.

This note reads the sources, looks for a way to run it from Rust without Python, and measures it on the reference machine. [ADR-0042](../decisions/ADR-0042-pocket-tts-voices.md) records the decision.

## Sources and licenses

| Part | License | Source |
|---|---|---|
| Code (`kyutai-labs/pocket-tts`, Python package and its Rust port) | MIT ✅ | [LICENSE](https://github.com/kyutai-labs/pocket-tts/blob/main/LICENSE) |
| Weights of `french`, `english` and the other languages | CC-BY-4.0 ✅ | [kyutai/pocket-tts-without-voice-cloning](https://huggingface.co/kyutai/pocket-tts-without-voice-cloning) (not gated) |
| Voice `estelle` | CC0 ✅: Kyutai's own recording `unmute-prod-website/developpeuse-3.wav` | [kyutai/tts-voices README](https://huggingface.co/kyutai/tts-voices/blob/main/README.md), section « unmute-prod-website »: « The others are our own recordings and you may use them as CC0 » |
| Voice `azelma` | CC BY 4.0: VCTK speaker p303 (`vctk/p303_023_enhanced.wav`) | VCTK corpus, CSTR, University of Edinburgh |

- **Voice cloning is gated.** `kyutai/pocket-tts` holds the weights that can clone a voice from a recording. Its terms must be accepted on Hugging Face, and they forbid « voice impersonation or cloning without explicit and lawful consent ». The repository without voice cloning carries the same CC-BY-4.0 weights and the same prohibited uses, without the gate. The package tries the gated weights first, then falls back to the open ones.
- **Predefined voices need neither.** A predefined voice is a file, `languages/<language>/embeddings/<voice>.safetensors`. It holds the state of the language model's attention (its KV cache and offsets) after Kyutai read the voice's recording, so no recording is read again. ✅ (`get_predefined_voice`, `_import_model_state` in `pocket_tts/utils/utils.py` and `models/tts_model.py`). A state works only with the weights it was computed with.
- **No phonemizer.** Text goes through a 4,000-token tokenizer (`tokenizer.json`, Hugging Face `tokenizers`), after a table replaces characters absent from training (quotes, « », `:` into `,`). Neither espeak-ng nor `piper-phonemize` is involved. ✅

## The model

| | `french` | `french_24l` | `english` (2026-10) |
|---|---|---|---|
| Layers of the language model | 6 | 24 | 6 |
| Parameters (language model + Mimi codec) | 89.4 M + 20.1 M | 316.0 M + 20.1 M | about the same as `french` |
| `model.safetensors` (BF16) | 219 MB | 672 MB | 219 MB |
| Voice state (`estelle`, `azelma`) | 7.6 MB | 30.3 MB | 7.2 MB |

`french` has 6 layers, not 16. `french_24l` is labelled a preview, « not distilled yet ». The flow head decodes each 80 ms frame in one step (Lagrangian Self Distillation), at temperature 0.3. The Mimi codec gives 24 kHz audio at 12.5 frames per second. Generation streams: Mimi decodes each frame on a second thread while the next one is generated.

## Running it from Rust

### sherpa-onnx 2.0.3: the voice is read again at every sentence

Read in `sherpa-onnx/csrc/offline-tts-pocket-impl.h` (v2.0.3, the version the workspace links):

- **The voice is a recording, never a state.** `GenerationConfig.reference_audio` is the only way to give a voice. The Mimi encoder's output is cached by a hash of the audio (`voice_embedding_cache_capacity`, 50 entries). But `GenerateSingleSentence` creates a fresh language model state for every sentence (`GetLmMainInitState`) and runs the voice through it again (`RunLmMain` over the voice embedding). That is the 0.7 s per sentence that AGENTS.md notes. No input takes a precomputed state, so Kyutai's predefined voices cannot be given.
- **French gives noise.** Non-English models need a start token before the voice (`insert_bos_before_voice: true` in `french.yaml`). sherpa-onnx does not add it. [PR #4148](https://github.com/k2-fsa/sherpa-onnx/pull/4148), which patches it into the encoder graph, is not merged and was tested on `french_24l` only.
- **No streaming inside a sentence.** All the frames of a sentence are generated before Mimi decodes them, so the first sound waits for the whole first sentence.
- **No French export.** sherpa-onnx has no export script for Pocket: `scripts/pocket-tts` only converts the tokenizer, and its English archive comes from [KevinAHM/pocket-tts-onnx](https://huggingface.co/KevinAHM/pocket-tts-onnx). Kyutai does not maintain an ONNX export (issue #186).
  - Community exports of French are `french_24l` (KevinAHM, stephvax, thewh1teagle).
  - [Alias-Alias/pocket-3-3-0-tts-onnx](https://huggingface.co/Alias-Alias/pocket-3-3-0-tts-onnx) has the 6-layer `french` in int8, but with weights older than Kyutai's French retraining of 1 October 2026, and its own voice format.

To run the chosen voices through sherpa-onnx, the following would have to change:

1. Export `french` and `english` (2026-10) to ONNX ourselves, with the start token, and publish the archive as a release asset.
2. Patch sherpa-onnx's C++:
   - the language model takes a state as input, or the state after the voice is kept and copied for every sentence;
   - the start token is added;
   - Mimi decodes as frames come.
3. Build sherpa-onnx from source instead of its prebuilt static libraries.

None of this exists upstream today.

### Kyutai's Rust port: the voices as they are

`kyutai-labs/pocket-tts` ships a Rust port in its `rust/` folder (MIT, version 4.0.1 in step with the Python package). It is built on [xn-ptts](https://github.com/gradium-ai/xn-ptts) (MIT OR Apache-2.0), through a fork pinned to a commit ([gabrieldemarmiesse/xn-ptts](https://github.com/gabrieldemarmiesse/xn-ptts), branch `pocket-tts-small-models`) that adds what Pocket's models need. Not candle, not ONNX.

- It loads every current model (`french`, `english`, the 24-layer ones) and the predefined voice states as Kyutai publishes them, with no conversion.
- Generation streams frame by frame through a callback, and stops on an `AtomicBool`.
- `--quantize` gives int8 weights at load, from the same `model.safetensors`.
- Released binaries target x86-64-v3 (AVX2). Kyutai's [PR #430](https://github.com/kyutai-labs/pocket-tts/pull/430) adds `-v2` builds for older CPUs: « `--quantize` is slower there (xn picks its int8 kernels at compile time), the default f32 mode is not ».
- Limits for Jarvis:
  - The crate is a program (`publish = false`), not a library.
  - The model depends on a git fork, which `deny.toml` refuses (`allow-git = []`). Jarvis vendors both instead (ADR-0042).
  - The SentencePiece tokenizer of community models needs CMake and a C++ compiler; the `tokenizers` one of Kyutai's models does not.
- **On the reference machine:**
  - Built with `target-cpu=native` (Ivy Bridge: AVX without AVX2), `--quantize` dies of `Illegal instruction` at the first request.
  - Built for `x86-64-v2`, as Kyutai documents, it runs.

Other Rust crates (`pocket-tts` 0.6.2 on candle, `unistorm10/pocket-tts-rs`) speak English only or are a few weeks old.

## Measures on the reference machine

**Machine.** Intel i5-3470, 4 cores, AVX without AVX2, shared with other workers: load average 5 to 10 before any run. So « ambient » is not at rest. JAR-123's calibration with Coqui VITS FR gave 380/776 ms in these conditions, against 102/536 ms at rest (JAR-86).

**Corpus and method.** The corpus of `jarvis-bench tts` (10 French answers, 10 English, of 1 to 4 sentences). Each sentence is synthesized in turn with the voice loaded once. Three figures:

- **First sound:** from the first sentence's request to its first audio.
- **Gaps:** an output that plays in real time once the first audio arrives counts every silence longer than 50 ms, within or between sentences.
- **Real-time factor:** synthesis time over speech length.

**Load and threads.** Under load, `nice -n 10 stress-ng --cpu 4` runs with the voice at nice 0, so the voice is above other programs. The Rust port runs with 4 threads (its default: Kyutai found 4 faster than 2 and 8).

**Harness.** The Rust port runs as `pocket-tts serve` and streams its WAV over HTTP; a client times the bytes as they come. This is not yet `jarvis-bench tts`, which runs sherpa-onnx only.

**Intelligibility.** Parakeet TDT v3 int8 (JAR-85's bench) transcribed the speech, resampled to 16 kHz, for a WER.

| Engine, model, precision | Load | First sound median / p90 / max | Real-time factor | Gaps > 50 ms (longest) | RAM | WER |
|---|---|---|---|---|---|---|
| Python 4.0.1, `french`, fp32, 1 thread | ambient | 335 / 542 / 711 ms | 1.23 | 70 (532 ms) | — | 7.5 % |
| Python 4.0.1, `french`, fp32, 2 threads | ambient | 422 / 490 / 512 ms | 1.45 | 163 (710 ms) | — | — |
| Rust, `french`, fp32 | ambient | 316 / 418 / 623 ms | 1.11 | 73 (473 ms) | 760 MiB | 10.5 % ¹ |
| Rust, `french`, fp32 | stress-ng, voice above | 407 / 613 / 792 ms | 1.25 | 121 (523 ms) | 757 MiB | 7.9 % |
| Rust, `french`, int8 | ambient | 543 / 1,326 / 2,036 ms | 1.51 | 147 (2,442 ms) | 364 MiB | 7.9 % |
| Rust, `french`, int8 | stress-ng, voice above | 690 / 1,961 / 2,122 ms | 1.80 | 253 (2,640 ms) | 379 MiB | 8.8 % |
| Rust, `english` + azelma, fp32 | ambient | 257 / 339 / 340 ms | 0.87 | 25 (410 ms) | 788 MiB | 1.0 % |
| Rust, `english` + azelma, int8 | ambient | 292 / 979 / 998 ms | 1.09 | 34 (953 ms) | 380 MiB | 0.5 % |

¹ The first Rust fp32 build (`target-cpu=native`), on the same French answers. The others are the `x86-64-v2` build. The two fp32 builds measure the same speed (1.09 and 1.11).

For comparison, from ADR-0032 (JAR-86, at rest): Coqui VITS CSS10, French, 102/536 ms, real-time factor 0.13, WER 7.0 %. sherpa-onnx's English Pocket, int8, 768/3,332 ms, real-time factor 1.21, WER 21.5 %.

- **French speaks right.** Its WER, 7.5 to 8.8 %, is that of Coqui VITS (7.0 %), with the same kind of errors:
  - numbers written in digits (« 9h30 », « 17h »);
  - a lone first word recognized as English (« D'accord » heard « Okay », « Non » heard « No », « C'est fait » heard « Perfect »);
  - « courriel à Marc » heard « courrier à la marque ».

  English loses one word in 205.
- **int8 is slower on this machine.** Without AVX2, xn's int8 kernels lose to f32: the real-time factor goes from 1.11 to 1.51 at ambient load. int8 halves the memory (about 370 against 770 MiB) and does not change the WER. The human's tower has AVX2, where Kyutai measures int8 faster (PR #430: 8.6 against 4.8 times real time on its machine).
- **French is near real time, not under it.**
  - At ambient load: fp32 has a real-time factor of 1.11. The first sound is quick (316 ms median), but a long sentence then has gaps: the speaker waits for frames.
  - Under load, with the voice above it: fp32 holds 407/613 ms and a factor of 1.25.
  - The tower's 0.27 says a modern CPU has four times the margin (estimate, per the decision of 2026-12-06 that the i5 is the floor, not a judge of latency).
- **The Rust port beats the official Python package** at the same load: 1.11 against 1.23, with a quicker first sound.
- **English runs faster than French** in fp32 (0.87 against 1.11), with a model of the same size: under real time at ambient load.

Artifacts (not in the repository): `<data>/reports/jar-123-pocket/` (`campaign.log`, one folder per run with the WAVs and `report.json`, `asr/reports/` for Parakeet). The two scripts are next to it: `pocket-bench.py` (Python package) and `pocket-http-bench.py` with `pocket-campaign.sh` (Rust port).

## Through Jarvis's sentence queue

The port's model code and the `ptts` crate are vendored in `vendor/` (ADR-0042) and behind `jarvis-bench tts --engine kyutai-pocket`. That command runs them through the voice's `Speaker` and `TtsEngine` port, as `jarvis-voice` will. A first run on the reference machine (5 answers, French estelle and English azelma, f32 chosen automatically for lack of AVX2, 4 threads) loads both voices in 6.2 s and peaks at 1,286 MiB for the two models.

Its timings are not a measure: other builds held the machine at a load average of 16 to 22, so the real-time factor was 2.2 and the first sound about 3 s. The engine's figures are to be measured again on a quiet machine, with the engine of `jarvis-voice`.

Through the queue, a sentence is spoken once it is wholly generated: the `TtsEngine` port takes a whole sentence. The frame-by-frame streaming above would need a port that streams.

## What Jarvis needs next

- **An engine `pocket` in `jarvis-voice`**, the ticket after JAR-123: an adapter of the `VoiceLoader` port over the vendored code, as `jarvis-bench`'s `kyutai` module does. It then lists the Pocket voices first in `models.lock` and removes VITS from the voices.
- **Until then**, `models.lock` lists the two Pocket voices after Coqui VITS:
  - French keeps a voice the build runs;
  - English gets « voice unavailable » at start (`VoiceSetupError::Engine`), as it got « no voice » before.
- **int8 on machines with AVX2** needs a release built for `x86-64-v3`, since xn chooses its int8 kernels at compile time (ADR-0042, point 4): the default build hands over at launch to the v3 one on a processor that has that level's instructions (JAR-179), once the packaging builds it and puts it beside; the i5-3470, with AVX but no AVX2, keeps the default build and speaks in f32.
- **`paste`** (RUSTSEC-2024-0436, unmaintained) came in through `pulp`, `xn-gemm` and `tokenizers`; no stable release of them drops it. The human refused an exception, so these crates are vendored with `pastey` instead (ADR-0042, `vendor/README.md`). Their copies go when upstream releases drop `paste`.
