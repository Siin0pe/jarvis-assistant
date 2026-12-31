# ADR-0087: The language models measured by S1, and two models for 16 GB cards

- Status: Proposed; the second try of a claim superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Date: 2026-12-13
- Ticket: JAR-41 (spike S1)
- Completes: [ADR-0071](ADR-0071-language-model-installed-at-first-start.md), which left each pick « to confirm by S1 »

## Context

ADR-0071 chose one language model per card size and left each pick to S1. S1 also had to answer whether llama-server reads Qwen's tool calls. Since then, JAR-317 found that the system prompt kept the model from calling its tools, and fixed it.

## What S1 measured

**The bench:**
- 98 realistic French requests over the 39 tools the app offers, about three per tool, plus requests that need no tool.
- The plugins' tools are read over MCP from the built servers, and the core's tools from its code.
- A request passes when the first tool called is the right one, or when no tool is called and none is needed.
- llama.cpp b13098, the release's pin, with the app's arguments (`--jinja`, 32k context, KV cache at `q8_0`), on an RTX 4070 Ti with 12 GB.
- The prompt and the second try are JAR-317's: an answer that claims an action, or says it cannot, with no tool call is asked again once with a 32-token thinking.

| Profile | Model | Right | First token or call, median / 90th percentile | Video memory |
| -- | -- | -- | -- | -- |
| 4 GB | Qwen3.5-4B `Q4_K_M` | 98 % (289/294) | 129 / 191 ms | 4.8 GB |
| 8 GB, the default | Qwen3.5-9B `Q4_K_M` | 96 % (283/294) | 169 / 218 ms | 7.1 GB |
| 12 GB | Qwen3.5-9B `Q8_0` | 97 % (285/294) | 241 / 306 ms | 10.5 GB |

**What llama-server does:**
- It parses Qwen3.5's tool calls (Qwen's XML format, `<tool_call><function=…>`) into valid JSON arguments.
- It keeps the dotted names (`reminders.create`).
- It streams the `tool_calls` as deltas, with `finish_reason` `tool_calls`.
- It stops generating within 32 ms when the client closes the connection.

The system prompt, 7 tools and « Bonjour. » make 1,137 prompt tokens, under §6.2's 2,000. The steps and the alternatives measured are in [docs/research/core-and-model.md](../research/core-and-model.md).

**Known limit, on every model:** `study.quiz_answer` is right 2 to 5 times in 6. During a quiz, the model judges the answer itself and does not call the tool, so the score is not counted.

## Decision

1. **The 4, 8 and 12 GB picks of ADR-0071 stay.** Each one passes the 95 % the human set, at a first token under 250 ms median.
2. **A 16 GB card gets two models**, as the human asked (2026-12-13), and the journey proposes the first.
   - **`16gb-qwen4`, proposed:** Qwen4-35B-A3B in ISTA-DASLab's GSQ-RCO `IQ3_XXS` build (`qwen4-35b-a3b-gsq-iq3-xxs`), with Qwen4's projector, already in the lock for the 32 GB profile.
     - ADR-0071 had named this build the challenger.
     - The build assigns a quantization type per tensor by a gradient-based search, and averages 3.25 bits per weight.
     - On its card it reaches 100.2 % of the base model's average over AIME25, GPQA-Diamond, LiveCodeBench v6, Terminal-Bench 2.1 and DeepSWE 1.1, two of which are agentic benchmarks.
     - It puts 14.03 GB on the card. The token embedding (1.02 GB) stays in system memory, and its n-gram table is read from the disk.
     - As a mixture of experts, it activates about 3 B parameters a token.
     - It is Apache-2.0, pinned at commit `5ad37d0` with each file's SHA-256 read from Hugging Face's tree API, and runs on b13098, which includes Qwen4's support (llama.cpp #33626, merged 2026-12-03).
     - Its second file is the n-gram table at `Q8_0`, saved under the build's second file name, as the model card says.
   - **`16gb`, kept:** Qwen3.8-27B `UD-Q3_K_XL`, dense, a 14.1 GB download.
     - A profile chosen before keeps its model and downloads nothing new.
     - It is the safe choice if Qwen4's tool calls turn out wrong (see below).
   - **Of two tiers for one card size, the first of the catalogue is proposed** (`propose_profile`).
3. **Each 16 GB row says what it is for**, in the HUD's words:
   - Qwen4 has the new strength `fastLarge`. Its line says it is the model of the 32 GB row, `mostCapable`, compressed for a 16 GB card, and that the n-gram table read from the disk makes its download the heavier; the 32 GB row's line says the reverse, so the two rows that name Qwen4-35B-A3B read as two quantizations of one model.
   - The 27B keeps `largeDense`: « Réponses plus fines, téléchargement plus léger. »
   - The download size stays on each row. No quality is claimed for one over the other, since neither was measured on this bench.
4. **The 32 GB profile keeps Qwen4-35B-A3B `Q4_K_M`.**

## Not measured

- **The 16 and 32 GB profiles.** Neither fits in the 12 GB of the bench machine, so a measure there would be wrong. The human chose to trust the GSQ build's published results, with the 27B kept beside it (2026-12-13).
- **The risk is the format of Qwen4's tool calls.** ADR-0071 noted that Qwen4's Jinja template is « for backward compatibility only ». A wrong format would show at once on a 16 GB card as no tool called at all, and the tools bench (`tools-bench.mjs`) runs as is on such a card.
- The vision projector with the GSQ build.
- **The GSQ model's video memory.** The catalogue holds 15,360 MiB (15.0 GiB), rounded up for margin from an estimate of 14,966 MiB. The proposal reads the card size, never this figure. The estimate adds:
  - 14.03 GB of weights on the GPU, from its model card;
  - Qwen4's projector;
  - the 1,422 MiB of KV cache and compute that the 27B row leaves, an upper bound, since only Qwen4's 10 sparse-attention layers hold a KV cache.

  The human chose not to measure it on the bench machine (2026-12-13).
- MTP speculative decoding.

## Consequences

- Choosing `16gb-qwen4` downloads about 37.9 GB: the model file, the n-gram table and the projector. The 27B's download is 14.1 GB. The free-space check of ADR-0071 counts it.
- `fastLarge` is added to `ModelStrength`. The change is additive: the HUD and the core ship together, so the protocol version does not change.

## Sources

- [ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF), its model card at commit `5ad37d0`: sizes, benchmarks and the n-gram file layout.
- [llama.cpp #33626](https://github.com/ggml-org/llama.cpp/pull/33626), Qwen4 support, and the [b13098 release](https://github.com/ggml-org/llama.cpp/releases/tag/b13098).
- The S1 report on JAR-41 (Linear).
