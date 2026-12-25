# ADR-0141: The context size is chosen: 32k, 128k or 256k

- Status: Proposed
- Date: 2026-12-24
- Ticket: JAR-586

## Context

Every model of the catalogue runs with 32,768 tokens (§6.3), while each accepts at least 262,144 (read in its file's header). The user wants Jarvis to keep more of a conversation and to read longer documents. A larger context takes more video memory: the KV cache grows with it, and what the card cannot hold goes to RAM, so answers slow down (ADR-0117).

## Decision

1. **« Contexte » is a setting of the core**: Automatic (the default), 32k, 128k or 256k. A `config.toml` without it takes Automatic. It can be changed by voice.
2. **The size is computed at each launch of the model server** and written in the profile launched, which the server, the context budget and the telemetry read. The active profile takes it once the server is ready. It applies to the built-in catalogue only: a model the user brought and a profile of `config.toml` keep their `ctxSize`.
3. **Automatic takes 128k when the model, the 96k more tokens and 1,024 MiB free fit the card** (`onboarding::policy::context_size`), else 32k, as for an unknown card. Each model's video memory per token lives in the catalogue beside its size at 32k: 2 × KV heads × key length × full-attention layers × 1.0625 bytes (`q8_0`), from the header of the pinned file. A size chosen by hand is kept whatever the card, and the setting says it may slow answers.
4. **A launch above 32k that fails is asked once more at 32k**, with a notice. A cancelled launch (`ModelError::Cancelled`) is never asked again, and the health relay stays quiet meanwhile.
5. **The tools get no more room than at 32k**, neither their half of the budget nor the tenth past which they are deferred: more tools make the model choose worse (ADR-0111).

## Consequences

- A change of the size starts the server again, which loses its prompt cache. A change made while a model loads, or during an answer, is launched after it, one that cuts it off included (`BetweenAnswers`). None starts during a models folder move: one given up launches it then. Choosing a size by hand tries it again, even the one a failed start fell back from. A profile and a size both asked in one answer may keep the profile unchanged, with its notice.
- A long conversation keeps its older exchanges up to the new limit, then drops them as before. Reading a full 128k with no cache takes about 44 s on an RTX 4060 (from the 2,190 tokens/s of ADR-0088), not measured.
- The video memory figures are computed, not measured, and `16gb-qwen4` takes those of the same model at `32gb`, its header not read.
- A failure at 32k too costs a second start before Jarvis says it.

## Not chosen

- A free number of tokens: three sizes are enough and can be checked.
- 128k for every card: on 8 GB the 9B spills into RAM and slows down (ADR-0088).
- `--ctx-size 0`: llama-server takes the model's maximum, with no regard for memory.
