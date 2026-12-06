# ADR-0042: Kyutai's Pocket TTS speaks French (estelle) and English (azelma)

- Status: Accepted (2026-12-06) for the voices, by the human; the runtime and the precision on CPUs without AVX2 are proposed (points 3 and 4)
- Date: 2026-12-06
- Ticket: JAR-123; JAR-99 and JAR-100 build the engine
- Supersedes: [ADR-0032](ADR-0032-speech-synthesis-voices.md), its choice of voices (Coqui VITS CSS10 for French, English open). Its rules on threads, priority and `min_sentence_chars` stay until the Pocket engine is measured in `jarvis-voice`.

## Context

ADR-0032 chose Coqui VITS CSS10 for French and left English open. Since then JAR-123 has measured Kokoro for English. On 6 December 2026 the human listened to the voices and rejected all three: VITS CSS10, Supertonic 3 and Kokoro. He chose Kyutai's Pocket TTS as Kyutai publishes it (Python package `pocket-tts`):

- French: model `french`, predefined voice `estelle`.
- English: model `english`, predefined voice `azelma`, whose pitch is the closest to estelle's (219 Hz against 229 Hz).
- int8 for both.

On his tower (Ryzen 5 5500X3D, 4 threads) he measured a WER of 3.1 % in int8 against 4.7 % in fp32 (Parakeet, 12 sentences × 2, a difference within noise), and a real-time factor of about 0.27. `french_24l` sounds better, but its real-time factor is about 1.

JAR-86 had rejected Pocket TTS because sherpa-onnx 2.0.3 runs it slower than real time. Two reasons were found in its source:

- it reads the reference voice again for every sentence;
- it decodes audio only once a whole sentence is generated.

[voice-pocket.md](../research/voice-pocket.md) reads Kyutai's sources, looks for a Rust path without Python, and measures the chosen voices on the reference machine. Its findings:

- **Licenses:**
  - code: MIT;
  - weights: CC-BY-4.0, in the Hugging Face repository without voice cloning, which is not gated;
  - estelle: Kyutai's own recording, CC0;
  - azelma: VCTK speaker p303, CC BY 4.0.

  Neither voice needs the gated weights that clone a voice from a recording.
- **A predefined voice is a state**: the language model's attention cache after the voice's recording, `languages/<language>/embeddings/<voice>.safetensors`. Loading it costs nothing per sentence.
- **sherpa-onnx 2.0.3 cannot take that state**:
  - it takes a recording only and reads it again at every sentence;
  - it adds no start token for French, so French gives noise;
  - there is no French export, and sherpa-onnx has no export script for Pocket.
- **Kyutai's own Rust port** (`kyutai-labs/pocket-tts/rust`, MIT, built on xn-ptts through a pinned git fork) loads the models and the states as they are and streams frame by frame. On the reference machine:
  - its int8 mode dies of `Illegal instruction` when built for the native CPU;
  - it runs when built for `x86-64-v2`, as Kyutai documents.
- **On the reference machine** (i5-3470, ambient load average 5 to 10 from other processes):

  | Voice | Precision | Load | First sound median / p90 | Real-time factor | WER |
  |---|---|---|---|---|---|
  | `french` + estelle | fp32 | ambient | 316 / 418 ms | 1.11 | 10.5 % |
  | `french` + estelle | fp32 | `stress-ng --cpu 4` niced 10 | 407 / 613 ms | 1.25 | 7.9 % |
  | `french` + estelle | int8 | ambient | 543 / 1,326 ms | 1.51 | 7.9 % |
  | `french` + estelle | int8 | `stress-ng --cpu 4` niced 10 | 690 / 1,961 ms | 1.80 | 8.8 % |
  | `english` + azelma | fp32 | ambient | 257 / 339 ms | 0.87 | 1.0 % |
  | `english` + azelma | int8 | ambient | 292 / 979 ms | 1.09 | 0.5 % |

  - French is as intelligible as Coqui VITS (7.0 %). Its first sound is quick, but it stays near real time on this machine, so long sentences have gaps.
  - Without AVX2, int8 is slower than fp32 and uses half the memory (about 370 against 770 MiB).

## Decision

1. **French: Pocket TTS `french` (6 layers, 110 M parameters) with the predefined voice `estelle`.** Not `french_24l`.
2. **English: Pocket TTS `english` (2026-10) with the predefined voice `azelma`.**
3. **Runtime (proposed): Kyutai's model code, not sherpa-onnx.** It loads the predefined voices as they are and streams within a sentence. sherpa-onnx would need four things that do not exist upstream:
   - our own ONNX export;
   - a C++ patch so that it takes a state;
   - the French start token;
   - a source build of sherpa-onnx.

   The dependency still has to be settled by JAR-99. Kyutai's port depends on a git fork of xn-ptts, which `deny.toml` refuses today, so one of these is needed:
   - an `allow-git` entry for the pinned commit;
   - vendoring the fork's model code (MIT OR Apache-2.0) into a workspace crate;
   - xn-ptts publishing Pocket's support on crates.io.
4. **Precision (proposed): int8 where the CPU has AVX2, fp32 otherwise.** int8 is the human's choice, and it is faster on his tower. On the reference machine fp32 is faster (1.11 against 1.51) and no less intelligible. The binary for CPUs without AVX2 is built for `x86-64-v2`, never for the native CPU, so that it runs on every one of them.
5. **The files are Kyutai's own**, pinned in `models.lock` to the commit `0fc18535` of `kyutai/pocket-tts-without-voice-cloning`, with their SHA-256: `model.safetensors`, `tokenizer.json` and the voice state of each language. No export of ours, so no release asset. `[models.voice]` gives them `engine = "pocket"`.

## Consequences

- **Attribution goes with the files and in Jarvis's notices:**
  - « Pocket TTS by Kyutai, CC BY 4.0 » for the weights;
  - « VCTK Corpus, speaker p303, by CSTR, University of Edinburgh (Christophe Veaux, Junichi Yamagishi, Kirsten MacDonald), CC BY 4.0 » for azelma, whose state is derived from that recording.

  estelle (CC0) and the code (MIT, its copyright notice kept if code is vendored) ask for nothing more. Kyutai's prohibited uses apply: no impersonation, and no generated audio passed off as a real person's recording.
- `models.lock` lists the two Pocket voices **after** Coqui VITS until `jarvis-voice` runs them (JAR-99, JAR-100). French therefore keeps a voice the build runs, and English gets « voice unavailable » at start instead of « no voice ». The PR that adds the engine moves them first and removes VITS from the voices.
- **`jarvis-voice` runs VITS only** (`SherpaLoader`). The Pocket engine is a new adapter of the `VoiceLoader` port, not a configuration of sherpa-onnx.
- On the reference machine French is near real time. The i5 is the floor Jarvis must run on, not a judge of latency (decision of 2026-12-06). The tower's 0.27 leaves a modern CPU four times the margin.
- **Changing a voice** is now a choice among Kyutai's predefined voices of the same model. Cloning a new voice from a recording needs the gated weights and their terms: it is not part of this decision.
- **ADR-0032's rules on threads and `min_sentence_chars`** were measured with VITS. Pocket's engine runs 4 threads of its own, generation and decoding on two more; JAR-99 measures them again in `jarvis-voice`.

## Sources

- The human's decision of 6 December 2026 (JAR-123), relayed by the orchestrator, with his measures on the tower.
- [voice-pocket.md](../research/voice-pocket.md): sources, sherpa-onnx's code, measures on the reference machine.
- [kyutai-labs/pocket-tts](https://github.com/kyutai-labs/pocket-tts) (code, `rust/`, PR #430), [kyutai/pocket-tts-without-voice-cloning](https://huggingface.co/kyutai/pocket-tts-without-voice-cloning), [kyutai/tts-voices](https://huggingface.co/kyutai/tts-voices) (README, section « unmute-prod-website »).
- sherpa-onnx 2.0.3: `sherpa-onnx/csrc/offline-tts-pocket-impl.h`; [PR #4148](https://github.com/k2-fsa/sherpa-onnx/pull/4148).
