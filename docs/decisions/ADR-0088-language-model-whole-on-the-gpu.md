# ADR-0088: The language model whole on the GPU: vision on the processor, one slot, llama-server's placement in the log

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-356
- Supersedes: the consequence of [ADR-0013](ADR-0013-model-server-supervision.md) that llama-server's output is never logged

## Context

llama-server places the model itself (`-ngl auto`, `--fit on`): every layer goes on the GPU when the projected use leaves a margin free on the card, 1,024 MiB by default (`--fit-target`), and the layers that do not fit run on the processor. A layer on the processor slows every token and takes the processor the voice synthesizes on.

Measured with the shipped llama-server (b13098) and the 8 GB profile (Qwen3.5-9B Q4_K_M, its F16 projector, 32k context, KV cache `q8_0`), from `--fit`'s own projection with `--verbose`:

| Launch | Language model on the GPU | Margin `--fit` keeps | Free memory needed for every layer |
|---|---|---|---|
| Projector on the GPU, 4 slots (llama-server's defaults) | 5,832 MiB | 2,147 MiB | 7,979 MiB |
| Projector on the processor, 4 slots | 5,832 MiB | 1,024 MiB | 6,856 MiB |
| Projector on the processor, 1 slot | 5,681 MiB | 1,024 MiB | 6,705 MiB |

- With the projector on the GPU, llama-server adds its worst case (1,124 MiB for this projector, `[mtmd] adding … to fit_params_target`) to the margin. An RTX 4060 has 8,187 MiB: every layer on the GPU would leave 208 MiB to the desktop, the browser and the WebView. In practice `--fit` keeps 26 of the 33 layers on the GPU, and the answer comes at 10 to 12 tokens per second.
- Each slot holds a recurrent state of its own (Qwen3.5's linear-attention layers): 201 MiB for the default 4 slots, 50 MiB for one. Jarvis runs one turn at a time ([ADR-0016](ADR-0016-orchestrator-and-event-bus.md)).
- Every tier of the catalogue keeps a margin near the projector's size or below it (ADR-0071), so the same squeeze holds from 8 to 16 GB.

llama-server writes its log, placement included, to its error output. With none of it logged, how many layers reach the GPU on a user's machine cannot be seen. At its default verbosity llama-server prints the message of a failed request (`send_error`, `SRV_ERR("task id = %d, error: %s")` in `tools/server/server-context.cpp`), which can quote the request: its whole output cannot go to the log. The prompt itself is printed only at debug verbosity (`SLT_DBG`, `SRV_DBG`, `common/log.h`), which Jarvis never sets.

## Decision

1. **The vision projector runs on the processor** (`--no-mmproj-offload`) on every profile that has one. It reads only screen captures, on request; the language model answers every turn.
2. **One slot** (`--parallel 1`).
3. **The margin stays llama-server's default** (1,024 MiB): what the desktop takes grows while Jarvis runs, and a model past the card's memory spills to shared memory on Windows, slower than a layer on the processor.
4. **llama-server's placement and speeds go to the log**, and nothing else: `jarvis-model`'s `server_log` lets through the lines of a closed list of llama.cpp sources (CUDA devices, `--fit`'s projection and decision, layers offloaded, buffer sizes, a failed GPU allocation, each answer's `print_timing`), whose messages are figures, device names and sizes. The launch fixes the line's shape (`--log-prefix --no-log-timestamps --log-colors off`); a line of another shape is not logged. `jarvis-process` gives each line of the error output to a function the caller chooses (`Child::spawn_reporting`) and still logs none itself.

## Consequences

- On an 8 GB card, the whole language model fits on the GPU while the rest of the machine takes up to 1,482 MiB of video memory (8,187 − 6,705), against 208 MiB with the projector on the GPU.
- Reading a screen capture costs processor time: the projector (876 MiB of F16 weights) encodes the image on the CPU, at a cost that grows with the image's visual tokens. The screen plugin bounds them: a look spends at most 1,280 tokens, shared between its screens ([plugins](../architecture/plugins.md)). Its time on the reference machine is not measured yet.
- The log shows, at each start, how many layers reached the GPU and what `--fit` decided, and after each answer its prompt and generation speeds: a slow model on a user's machine can be explained from their log.
- A new line worth logging is a new entry in `server_log`'s list, with a test; a debug verbosity is never passed to llama-server.

## Sources

- llama.cpp b13098 (`7b9a6d7ec`), the shipped build: `llama-server --help` (`--fit`, `--fit-target` default 1024, `--mmproj-offload` default enabled, `--parallel`, `--log-prefix`, `--log-timestamps`, `--log-colors`); `common/log.cpp` (line prefix: level letter and a space); `common/log.h` (verbosity levels); `tools/server/server-common.h` and `server-context.cpp` (`SLT_*`/`SRV_*` levels, `send_error`, `print_timings`).
- `--fit`'s projections above: `llama-server --verbose` with the app's arguments on an RTX 4060 with 8 GB, Windows 11, driver 610.88. The card is shared with a running Jarvis during the measure, which changes only the free memory `--fit` sees, not the use it projects.
