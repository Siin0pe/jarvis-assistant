# ADR-0088: The language model whole on the GPU: vision on the processor, one slot, llama-server's placement in the log

- Status: Proposed; point 3 (one slot) superseded by [ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md)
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

The projector's place sets the time of a screen capture. Measured on the same card with a Ryzen 5 5500X3D (6 cores, shared with other work), 7,107 MiB of video memory free at launch, synthetic captures, the median of three reads:

| Launch | Layers on the GPU | Answer speed | Prompt speed | 1504x832 capture (1,243 tokens) |
|---|---|---|---|---|
| Projector on the processor | 33/33 | 43 tokens/s | 2,190 tokens/s | 27 s |
| Projector on the processor, 512 tokens per image | 33/33 | 43 tokens/s | 2,190 tokens/s | 8 s (501 tokens) |
| Projector on the GPU, 1,280 tokens per image | 28/33 | 12 to 25 tokens/s | 850 tokens/s | 1.6 to 3.9 s |
| Projector on the GPU, margin cut to keep 33 layers (`--fit-target 0`) | 33/33 | 42 tokens/s | 2,110 tokens/s | 1.1 s, 449 MiB left free |

- On the processor, the time grows with the image's tokens: 3.6 s for 252, 5.9 s for 385, 8 s for 501, 13 s for 761, 27 s for 1,243, 54 s for a whole 1920x1080 capture (2,061).
- Asked to copy a window's title, a code line in an 11 px font and an invoice's total, the model reads them at 1,243 and 761 tokens, reads the title and the code line at 501 with a slip in the total, and invents the code at 385 and 252.
- llama-server warns that Qwen-VL models need 1,024 image tokens for grounding (boxes and coordinates). Jarvis asks the projector for text and layout, never for coordinates.

llama-server writes its log, placement included, to its error output. With none of it logged, how many layers reach the GPU on a user's machine cannot be seen. At its default verbosity llama-server prints the message of a failed request (`send_error`, `SRV_ERR("task id = %d, error: %s")` in `tools/server/server-context.cpp`), which can quote the request: its whole output cannot go to the log. The prompt itself is printed only at debug verbosity (`SLT_DBG`, `SRV_DBG`, `common/log.h`), which Jarvis never sets.

## Decision

1. **The vision projector runs on the processor** (`--no-mmproj-offload`) on every profile that has one. It reads only screen captures, on request; the language model answers every turn. On the GPU it costs five layers on the 8 GB card and slows every answer two to three times; keeping the layers takes the margin of decision 3 down to 449 MiB.
2. **The user chooses how finely an image is read** (« Lecture de l'écran » in the settings' model section, `CoreSettings::screenReading`), passed as `--image-max-tokens`; llama-server shrinks a larger image:
   - « Rapide » (`fast`): 512 visual tokens, about 8 s per screen on the processor. 512 is the least that keeps a title and a line of code legible; a detail the model cannot read is read again through a zone of the screen, which keeps its own resolution within 512 tokens (about 720x720 pixels).
   - « Précise » (`precise`): 1,280 visual tokens, the screen plugin's whole look, about 27 s per screen on the processor; small figures are read.
   - The default follows the projector's place (`ScreenReading::for_projector`, `PROJECTOR_PLACE` in `jarvis-protocol`): « Rapide » on the processor, « Précise » on the GPU, where a precise read takes about 2 s. A change starts the model server again, through the profile manager's restart (`ProfileManager::follow_launch_settings`), as a profile choice does.
3. **One slot** (`--parallel 1`).
4. **The margin stays llama-server's default** (1,024 MiB): what the desktop takes grows while Jarvis runs, and a model past the card's memory spills to shared memory on Windows, slower than a layer on the processor.
5. **llama-server's placement and speeds go to the log**, and nothing else: `jarvis-model`'s `server_log` lets through the lines of a closed list of llama.cpp sources (CUDA devices, `--fit`'s projection and decision, layers offloaded, buffer sizes, a failed GPU allocation, each answer's `print_timing`), whose messages are figures, device names and sizes. The launch fixes the line's shape (`--log-prefix --no-log-timestamps --log-colors off`); a line of another shape is not logged. `jarvis-process` gives each line of the error output to a function the caller chooses (`Child::spawn_reporting`) and still logs none itself.

## Consequences

- On an 8 GB card, the whole language model fits on the GPU while the rest of the machine takes up to 1,482 MiB of video memory (8,187 − 6,705), against 208 MiB with the projector on the GPU.
- Reading a screen capture costs processor time: the projector (876 MiB of F16 weights) encodes the image on the CPU, about 8 s for one screen. The screen plugin shares a look's 1,280 tokens between its screens ([plugins](../architecture/plugins.md)) and « Rapide » bounds each image to 512, so a look at three screens (405 tokens each) takes about 20 s. These two times are the target of a look on the 8 GB profile ([numbers](../rules/numbers.md)); « Précise » takes about 27 s for one screen.
- `PROTOCOL_VERSION` is 49: `CoreSettings` has `screenReading`. The model can change it too (`settings.set`, `screenReading`), as a setting it changes directly.
- A smaller projector (a quantized `mmproj`) would leave room on the GPU beside the whole model; the catalogue ships the F16 one.
- The log shows, at each start, how many layers reached the GPU and what `--fit` decided, and after each answer its prompt and generation speeds: a slow model on a user's machine can be explained from their log.
- A new line worth logging is a new entry in `server_log`'s list, with a test; a debug verbosity is never passed to llama-server.

## Sources

- llama.cpp b13098 (`7b9a6d7ec`), the shipped build: `llama-server --help` (`--fit`, `--fit-target` default 1024, `--mmproj-offload` default enabled, `--parallel`, `--log-prefix`, `--log-timestamps`, `--log-colors`); `common/log.cpp` (line prefix: level letter and a space); `common/log.h` (verbosity levels); `tools/server/server-common.h` and `server-context.cpp` (`SLT_*`/`SRV_*` levels, `send_error`, `print_timings`).
- `llama-server --help` and the `load_hparams` lines of its log for `--image-max-tokens` (default 2,116 for this projector, read from the model) and the grounding warning.
- The table of capture times: the shipped llama-server on an RTX 4060 with 8 GB (driver 610.88) and a Ryzen 5 5500X3D, `--verbose`, the app's arguments, three synthetic 1920x1080 desktops (a code editor in Consolas 11 px, a notepad window with a total) sent to `/v1/chat/completions` with `max_tokens` 1; answer speed over 128 tokens, prompt speed over a 9,205-token text prompt.
- `--fit`'s projections above: `llama-server --verbose` with the app's arguments on an RTX 4060 with 8 GB, Windows 11, driver 610.88. The card is shared with a running Jarvis during the measure, which changes only the free memory `--fit` sees, not the use it projects.
