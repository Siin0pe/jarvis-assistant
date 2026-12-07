# ADR-0042: Kyutai's Pocket TTS speaks French (estelle) and English (azelma)

- Status: Accepted (by the human, 2026-12-06)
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
3. **Runtime: Kyutai's model code, not sherpa-onnx.** It loads the predefined voices as they are and streams within a sentence. sherpa-onnx would need four things that do not exist upstream:
   - our own ONNX export;
   - a C++ patch so that it takes a state;
   - the French start token;
   - a source build of sherpa-onnx.

   **Vendored, not a git dependency** (the human's decision of 2026-12-06). `deny.toml` keeps refusing git sources (`allow-git = []`). The code is copied into `vendor/`, with its licenses, pinned to the commits below and listed in `vendor/README.md` with every change made to it:
   - `vendor/xn-ptts/`: the `ptts` crate of the fork [gabrieldemarmiesse/xn-ptts](https://github.com/gabrieldemarmiesse/xn-ptts) at commit `7efa26973f81bba42cf2ace8da2c1eb9b605d54d`, the one Kyutai's port pins. MIT OR Apache-2.0.
   - `vendor/pocket-tts/`: the model code of Kyutai's port (`rust/src/`) at commit `e6d97d446bb145d0f188088e8f589753354ffe09`, as a library. MIT. The crate is not on crates.io upstream (`publish = false`).

   Neither folder is a workspace member: workspace members use them as path dependencies (`pocket-tts` in `[workspace.dependencies]`). `xn` and every other dependency come from crates.io. `cargo deny check` passes on licenses, bans and sources.

   **No `paste`, updated ourselves** (the human's decision of 2026-12-06, who refused an exception for the advisory). `paste` 1.0.15 is unmaintained ([RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436)), and three crates of the model's tree used it: `pulp` and the `xn-gemm` crates (xn's matrix products), and `tokenizers`. None had a stable release without it: `pulp` 0.22.3 and `xn-gemm` 0.20.2 are the latest, and only `tokenizers` 1.0's release candidates drop it. So the crates that used or declared it are copied into `vendor/` at their locked versions (`pulp` 0.22.3, seven `xn-gemm*` 0.20.2, `tokenizers` 0.23.2; MIT, and Apache-2.0 for `tokenizers`). They take [`pastey`](https://github.com/as1100k/pastey) 0.2.3 (MIT OR Apache-2.0), the maintained fork with the same macro, in place of `paste`. They keep their names and versions through `[patch.crates-io]`: an update, not a mask. `cargo tree -i paste` is empty and the advisory is gone, with no exception in `deny.toml`. The day a release drops `paste`, its copy goes.

   Two of the repository's checks are adapted, with the human's agreement of 2026-12-06:
   - `check-file-length.mjs` does not read `vendor/`. The vendored code stays as upstream wrote it, so that its diff with upstream stays readable; it has files past 500 lines (`synth.rs`, 2,211).
   - `check-prereleases.mjs` allows `ptts` at exactly `0.4.0-rc.3`, the fork's version, as ADR-0040 allows `ort` at `2.0.0-rc.15`. The exception goes when the vendored copy moves to a stable release.

   The vendored code builds with the workspace's MSRV (Rust 1.92) and without any warning. It is formatted by `cargo fmt`, the fork with its own `rustfmt.toml`, so formatting changes nothing in it.
4. **Precision: int8 only where the processor has AVX2, fp32 otherwise, chosen at run time** (the human's decision of 2026-12-06). On the reference machine, without AVX2, fp32 is faster: 1.11 against 1.51 at ambient load, 1.25 against 1.80 under load. It is also as intelligible. On the human's tower, with AVX2, int8 is faster (real-time factor about 0.27) and uses half the memory. Above 1 on the i5 is accepted, and reported as an estimate: the i5 is the floor Jarvis must run on, and latency is judged on larger machines (AGENTS.md).

   xn chooses its int8 kernels **when it is compiled** (`#[cfg(target_feature = "avx")]` in `xn/src/quantized/k_quants.rs`), while its f32 matrix products (`xn-gemm`) choose theirs at run time. Hence:
   - The run-time rule is « int8 when the build has AVX2 and the CPU has it » (`cfg!(target_feature = "avx2")` and `is_x86_feature_detected!("avx2")`). A build without AVX2 has scalar int8 kernels even on a CPU that has it, so it runs fp32. On aarch64 NEON is always there, so int8 is used.
   - xn's « avx » int8 kernels use AVX2 instructions. A build for a CPU with AVX but without AVX2 (`target-cpu=native` on the i5, Ivy Bridge) dies of `Illegal instruction` at its first int8 sentence, so such a build is never shipped. A build for `x86-64-v2` or the default `x86-64` runs everywhere, in fp32.
   - int8 on machines with AVX2 therefore needs a release built for `x86-64-v3`, beside the default one. That is a packaging choice for distribution (JAR-35 to JAR-37). Until then every x86 build speaks in fp32.
5. **The files are Kyutai's own**, pinned in `models.lock` to the commit `0fc18535` of `kyutai/pocket-tts-without-voice-cloning`, with their SHA-256: `model.safetensors`, `tokenizer.json` and the voice state of each language. No export of ours, so no release asset. `[models.voice]` gives them `engine = "pocket"`.

## Consequences

- **Attribution goes with the files and in Jarvis's notices:**
  - « Pocket TTS by Kyutai, CC BY 4.0 » for the weights;
  - « VCTK Corpus, speaker p303, by CSTR, University of Edinburgh (Christophe Veaux, Junichi Yamagishi, Kirsten MacDonald), CC BY 4.0 » for azelma, whose state is derived from that recording.

  estelle (CC0) and the code (MIT and Apache-2.0, whose license files `vendor/` keeps) ask for nothing more. Kyutai's prohibited uses apply: no impersonation, and no generated audio passed off as a real person's recording.
- `jarvis-bench tts --engine kyutai-pocket` measures the voices through the vendored code and the voice's sentence queue, as the engine of `jarvis-voice` will run them.
- `models.lock` lists the two Pocket voices **after** Coqui VITS until `jarvis-voice` runs them (the ticket that follows JAR-123, then JAR-99 and JAR-100). French therefore keeps a voice the build runs, and English gets « voice unavailable » at start instead of « no voice ». The PR that adds the engine moves them first and removes VITS from the voices.
- **`jarvis-voice` runs VITS only** (`SherpaLoader`). The Pocket engine is a new adapter of the `VoiceLoader` port, not a configuration of sherpa-onnx.
  - The `TtsEngine` port takes a whole sentence's speech. Pocket's first sound could come after its first frames instead of its whole first sentence, which needs a port that streams.
- **Updating the vendored code** is a copy of the new upstream commit, or crates.io package, plus the changes `vendor/README.md` lists. The copies of `pulp`, `xn-gemm` and `tokenizers` add about 3 MB of source to the repository, and they are ours to update until their upstreams drop `paste`. A move to crates.io, once xn-ptts publishes Pocket's support, removes the copy and the pre-release exception.
- On the reference machine French is near real time. The i5 is the floor Jarvis must run on, not a judge of latency (decision of 2026-12-06). The tower's 0.27 leaves a modern CPU four times the margin.
- **Changing a voice** is now a choice among Kyutai's predefined voices of the same model. Cloning a new voice from a recording needs the gated weights and their terms: it is not part of this decision.
- **ADR-0032's rules on threads and `min_sentence_chars`** were measured with VITS. Pocket's engine runs 4 threads of its own, generation and decoding on two more; JAR-99 measures them again in `jarvis-voice`.

## The engine in `jarvis-voice` (JAR-128, 2026-12-07)

- The Pocket engine is built: `tts/engine/pocket.rs`, an adapter of the `VoiceLoader` port, beside sherpa-onnx's. int8 where the build and the processor have AVX2, f32 otherwise; xn's threads stay at one per processor, since `xn::set_num_threads` writes `RAYON_NUM_THREADS` into the process's environment, unsound once other threads run.
- **VITS stays in the catalog**, after the two Pocket voices: Pocket is each language's default, VITS a French voice to choose. Ticket JAR-128 decided this, against the consequence above that removed it.
- Speech is played as it is computed: each pass of Kyutai's decoder is one part, played at once. Two changes to the vendored decoder (`vendor/README.md`): it checks the stop flag before each pass, and it takes 4 frames at most per pass. Under load, its passes had doubled in size up to 21 frames, and a stop waited for the pass under way.
- Estimates on the reference machine (i5-3470, f32, the Pocket stack optimized), measured with `pocket_model`'s ignored test. It was never at rest that night: about ten other workers kept its load average near 17.
  - Under that load: first sound 0.74 to 0.94 s, real-time factor 2.2 to 2.9.
  - With `stress-ng --cpu 4` at nice 10 on top: first sound 0.81 to 1.09 s, real-time factor 2.8 to 3.4.

  A real-time factor above 1 means playback waits between parts. JAR-123's measure at rest was 1.11. These numbers are estimates, not a verdict on the machine.

## Sources

- The human's decision of 6 December 2026 (JAR-123), relayed by the orchestrator, with his measures on the tower.
- [voice-pocket.md](../research/voice-pocket.md): sources, sherpa-onnx's code, measures on the reference machine.
- [kyutai-labs/pocket-tts](https://github.com/kyutai-labs/pocket-tts) (code, `rust/`, PR #430), [kyutai/pocket-tts-without-voice-cloning](https://huggingface.co/kyutai/pocket-tts-without-voice-cloning), [kyutai/tts-voices](https://huggingface.co/kyutai/tts-voices) (README, section « unmute-prod-website »).
- sherpa-onnx 2.0.3: `sherpa-onnx/csrc/offline-tts-pocket-impl.h`; [PR #4148](https://github.com/k2-fsa/sherpa-onnx/pull/4148).
- [xn](https://crates.io/crates/xn) 0.2.12: `src/quantized/k_quants.rs`, `src/lib.rs`.
- The human's decisions of 6 December 2026, relayed by the orchestrator: Pocket TTS everywhere, int8 only with AVX2, vendoring, the two check exceptions, no exception for `paste` but an update to `pastey`.
- The crates.io index of `pulp`, `xn-gemm`, `xn-gemm-common` and `tokenizers` (2026-12-06), for which versions depend on `paste`.
