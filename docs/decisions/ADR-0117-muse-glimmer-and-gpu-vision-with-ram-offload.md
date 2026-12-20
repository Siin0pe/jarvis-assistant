# ADR-0117: Muse Glimmer 1.5 beside Qwen4-35B-A3B, vision and compute on the GPU, automatic weight offload to RAM

- Status: Proposed
- Date: 2026-12-20
- Ticket: JAR-467
- Supersedes: decision 1 of [ADR-0088](ADR-0088-language-model-whole-on-the-gpu.md) (`--no-mmproj-offload` on the processor)
- Completes: [ADR-0087](ADR-0087-s1-language-models-measured.md) (catalogue models) and [ADR-0070](ADR-0070-llama-server-cuda-sidecar.md) (`llama-server` release pin)

## Context

The 32 GB tier of the catalogue held only one model (`Qwen4-35B-A3B` `Q4_K_M`, a 35 B mixture of experts, 33.5 GB download). Users on larger cards or machines with ample system RAM had no dense alternative there, and `policy::fits` refused any tier whose `card_gib` exceeded GPU VRAM even when the machine had enough RAM for partial weight offloading.

Meanwhile, **Muse Glimmer 1.5** (`Muse-Glimmer-1.5-30B`, Meta AI, Apache-2.0) was published as a 30 B dense multimodal model (text + 1.8 B vision encoder) with strong published agentic/coding benchmarks and a lighter download (`Q4_K_M` + `mmproj-Q8_0`: 19.8 GB). Its vision projector requires `llama.cpp` #35153 (merged 2026-12-18), newer than the previously pinned `b13098`.

Finally, ADR-0088 placed the vision projector (`mmproj`) on the CPU (`--no-mmproj-offload`) to keep an 8 GB card from spilling layers, costing 8 to 27 seconds of CPU time per screen capture. The maintainer chose instead to keep all compute and the vision transformer directly on the GPU (`--mmproj-offload`), letting `llama-server` automatically offload excess language weights (dense layers or MoE experts) to system RAM when a model exceeds free VRAM.

## Decision

1. **Add Muse Glimmer 1.5 (30 B) beside Qwen4-35B-A3B at the 32 GB tier (`32gb-glimmer`).**
   - `models.lock` pins `ggml-org/Muse-Glimmer-1.5-30B-GGUF` at commit `4d7120d7c9272fb8b6a99856c30d1a551dcbc2aa` (Apache-2.0): `Muse-Glimmer-1.5-30B-Q4_K_M.gguf` (19.25 GB; embeddings, output and attention kept at `Q8_0`) and `mmproj-Muse-Glimmer-1.5-30B-Q8_0.gguf` (2.06 GB).
   - `32gb` (`Qwen4-35B-A3B`) stays first at 32 GiB so existing `config.toml` choices and recommendations do not change; `32gb-glimmer` (`ModelStrength::DenseCapable`) sits beside it.
2. **Bump the shipped Windows `llama-server` to `b13551` (CUDA 13.5, 2026-12-20).**
   - Includes `llama.cpp` #35153 and #35195 (Muse Glimmer 1.5 vision and BF16 accumulation) and `--moe-cache-fit`.
   - Same DLL set and `cudart` bundle as `b13098`, verified by SHA-256 and ZIP central directory.
3. **Keep vision (`mmproj`) and compute on the GPU, with automatic RAM weight offloading.**
   - `PROJECTOR_PLACE` moves to `ProjectorPlace::Gpu`: `LaunchSpec` passes `--mmproj-offload` instead of `--no-mmproj-offload`, and `ScreenReading::default()` becomes `ScreenReading::Precise` (1,280 visual tokens, about 2 s on GPU).
   - `LaunchSpec` passes `--moe-cache-fit` alongside `llama-server`'s default `-ngl auto`, `--fit on`, `--op-offload` and `--moe-cache-cpu-share 0`:
     - On MoE models (`Qwen4-35B-A3B`), when the model exceeds free GPU memory, `common_moe_cache_fit` keeps dense weights, KV cache, compute and a dynamic GPU expert cache on the card while placing excess experts in pinned RAM, with `cpu_share = 0` so all compute stays on the GPU.
     - On dense models (`Muse-Glimmer-1.5-30B`, `Qwen3.5`, `Qwen3.8`), `common_moe_cache_fit` is a no-op (`n_expert == 0`) and `common_fit_apply` (`--fit on`) keeps `mmproj`, KV cache, compute and as many layers as fit on the GPU while offloading excess layer weights to RAM automatically.
   - `server_log` allows `common_moe_cache_fit:` and `llama_moe_cache:` lines so automatic MoE cache and RAM offload decisions appear in the log.
4. **Allow hybrid GPU + RAM selection in onboarding (`policy::fits`).**
   - `propose_profile` still recommends the largest tier that fits wholly in GPU VRAM.
   - `policy::fits` also accepts a larger model when the GPU meets `MIN_HYBRID_GPU_GIB` (8 GiB, proposed, enough for vision + KV + compute) and `vram + (ram - RAM_OS_RESERVE_MIB)` (with `RAM_OS_RESERVE_MIB` = 8 GiB, proposed) reaches the model's estimated footprint (`model.vram_mib`). When system RAM is unknown, only GPU-fitting tiers pass.

## Not measured

- **Muse Glimmer 1.5 (30 B) on this machine.** The bench card lacks the VRAM to run a full 30 B GPU evaluation; its 21.5 GiB footprint estimate (17.92 GiB weights + 1.91 GiB Q8_0 projector + ~1.7 GiB KV/compute) and tool-calling quality in French are not yet measured on `scripts/s1-bench/tools-bench.mjs`.
- **8 GB card answer speed with GPU `mmproj`.** ADR-0088 measured that putting Qwen3.5-9B's F16 projector on an 8 GB GPU pushes 5 layers to RAM (12–25 tokens/s vs 43 tokens/s) in exchange for ~2 s screen captures instead of 8–27 s on CPU.
- **Hybrid offload thresholds (`MIN_HYBRID_GPU_GIB` = 8 GiB, `RAM_OS_RESERVE_MIB` = 8 GiB).** Proposed; to tune from real user logs.

## Consequences

- Both `Qwen4-35B-A3B` and `Muse-Glimmer-1.5-30B` can be chosen on 32 GB GPUs and on 12–24 GB GPUs with 32+ GB RAM, with `llama-server` sizing the GPU/RAM split automatically at start.
- Screen captures run on the GPU by default (`Precise`, 1,280 visual tokens).
- `ModelStrength::DenseCapable` is added to the protocol and its TypeScript binding (`ModelStrength.ts`); `CoreSettings::default().screen_reading` becomes `ScreenReading::Precise`.

## Sources

- [ggml-org/Muse-Glimmer-1.5-30B-GGUF](https://huggingface.co/ggml-org/Muse-Glimmer-1.5-30B-GGUF) at commit `4d7120d7c9272fb8b6a99856c30d1a551dcbc2aa` (Apache-2.0, `USAGE_POLICY.md`).
- [llama.cpp #35153](https://github.com/ggml-org/llama.cpp/pull/35153) (Muse Glimmer 1.5 vision), [llama.cpp #35195](https://github.com/ggml-org/llama.cpp/pull/35195) (BF16 accumulation), [llama.cpp b13551](https://github.com/ggml-org/llama.cpp/releases/tag/b13551).
- `ggml-org/llama.cpp`: `common/fit.cpp`, `common/common.cpp` (`common_moe_cache_fit`), `docs/moe-cache.md`, `common/arg.cpp` (`--mmproj-offload`, `--moe-cache-fit`, `--moe-cache-cpu-share`, `--op-offload`).
