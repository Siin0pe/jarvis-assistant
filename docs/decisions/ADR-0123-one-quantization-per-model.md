# ADR-0123: One quantization per model in the catalogue; the 12 GB and 16 GB Qwen4 profiles retired

- Status: Proposed
- Date: 2026-12-23
- Ticket: JAR-474
- Supersedes: decisions 1 (the 12 GB pick stays) and 2 (a 16 GB card gets two models) of [ADR-0087](ADR-0087-s1-language-models-measured.md), for the 12 GB and 16 GB cards
- Completes: [ADR-0117](ADR-0117-muse-glimmer-and-gpu-vision-with-ram-offload.md) (the two models at the top of the list)

## Context

The catalogue listed seven profiles for five models: `Qwen3.5-9B` twice (`8gb` in `Q4_K_M`, `12gb` in `Q8_0`) and `Qwen4-35B-A3B` twice (`16gb-qwen4` in `IQ3_XXS`, `32gb` in `Q4_K_M`). A user chose between two rows of one name. The « ou dès 8 Go + RAM » note was shown from 32 GB up only, so `Qwen4-35B-A3B` at 32 GB said it ran from 8 GB while the same name at 16 GB, above it, did not.

ADR-0117 made the note true for every model larger than the card: `policy::fits` accepts it when the card holds at least 8 GiB and the card plus the RAM beyond 8 GiB reach the model's footprint.

## Decision

1. **One version per model.** The list offers `Qwen3.5-4B`, `Qwen3.5-9B`, `Qwen3.8-27B`, `Qwen4-35B-A3B` and `Muse-Glimmer-1.5-30B`, each name once.
2. **`12gb` and `16gb-qwen4` are retired, not deleted.** A `Tier` carries `retired`. A retired profile is in the profiles, the journey's models and the notices' names only when it is the choice recorded in `config.toml` (`size_profiles` and `models` take the saved choice). Without that choice neither appears anywhere, and `tiers`, which the proposal reads, never holds one. A recorded `12gb` or `16gb-qwen4` keeps its model, downloads nothing new and stays shown (ADR-0087's « a profile chosen before keeps its model »). `config.toml` is not rewritten.
3. **The two 32 GB models are 24 GB models**, under the same profile names `32gb` and `32gb-glimmer`, so recorded choices stay valid. Their estimates, 21.2 and 21.5 GiB with vision at 32k, fit a 24 GB card (ADR-0117). The proposal is still the largest tier the card reaches, and the first of two tiers of one size: a 24 GB card gets `Qwen4-35B-A3B`.
4. **« ou dès 8 Go + RAM » is shown on every model above 8 GB** (`texts/onboarding.ts`, `memory`), not from 32 GB up.

## Consequences

- A 12 GB card is proposed `Qwen3.5-9B` `Q4_K_M` (`8gb`), a 16 GB card `Qwen3.8-27B` (`16gb`), a 24 or 32 GB card `Qwen4-35B-A3B` (`32gb`). The 16 GB card runs a dense 27B in `UD-Q3_K_XL` that ADR-0087 had kept as the safe choice, where it was proposed Qwen4 `IQ3_XXS`.
- Nobody is sent to a larger download without asking: a retired `16gb-qwen4` is not replaced by the 33.5 GB `32gb` (ADR-0117), and `12gb` is not replaced by the lower-quality `8gb` (ADR-0087).
- The `models.lock` entries of the retired profiles stay: a recorded choice installs from them.
- Removing a model later is one `retired: true` in `jarvis_models::catalogue`.

## Not measured

- `Qwen4-35B-A3B` `Q4_K_M` offloading about 5 GB of experts to RAM on a 16 GB card, and the answer speed of the 27B `UD-Q3_K_XL` against the retired Qwen4 `IQ3_XXS` on the same card.
- The `config.toml` of a user whose profile list names a retired profile by hand: it is read as written, as any list the user writes.
