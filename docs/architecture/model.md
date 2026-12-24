# Model server

`jarvis-model` and `jarvis-models`: llama-server, its requests and the installed models.

## Model server

Status: **built** in `jarvis-model` for starting and supervising the server ([ADR-0013](../decisions/ADR-0013-model-server-supervision.md));
profile switching is built in `jarvis-core` (`ProfileManager`, [ADR-0018](../decisions/ADR-0018-profile-manager.md)), the active profile kept in `config.toml` through `ConfigStore`; the chat client is `LlamaClient`.
Model choices from spec §6.3, to be confirmed by the S1 spike (JAR-41).

The `down` state is announced and can be left while Jarvis runs (**built**).
`relay_model_health` publishes `model.health`, and when the server passes to `down` it also publishes one notice, in the answers' language, said aloud like the other model notices: the model is down, restart it in the settings.
Not during a profile switch, which goes back to the previous model and tells its own failures. The transition is read from the last state relayed, so an unchanged `down` says it a single time.
There is no automatic start after `down` (ADR-0013): `profile.select` of the active profile starts the server again on that profile when its state is `down`, in the background and under the one-switch-at-a-time rule, and does nothing otherwise;
a start that fails says so with a notice. The HUD's model settings do not send the profile already active, so only another client of the core can restart the server.

| Setting | Value |
|---|---|
| Server | llama-server, started and supervised by `LlamaServerManager` (`ModelServer` trait), listening on 127.0.0.1 only, `--jinja`, no web UI |
| Binary | Given to the manager by the shell: `llama-server` next to the Jarvis executable, where Tauri puts a sidecar (shipped: the CUDA build, [ADR-0070](../decisions/ADR-0070-llama-server-cuda-sidecar.md)), or `JARVIS_LLAMA_SERVER` in a development build |
| Model | Catalogue profiles: five models, one quantization each (`Qwen3.5-4B`, `Qwen3.5-9B`, `Qwen3.8-27B`, `Qwen4-35B-A3B`, `Muse-Glimmer-1.5-30B`), with retired `12gb` and `16gb-qwen4` kept only when recorded in `config.toml`; files named in the profile, inside `<data>/models/` or the chosen models folder ([ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)) ([ADR-0087](../decisions/ADR-0087-s1-language-models-measured.md), [ADR-0117](../decisions/ADR-0117-muse-glimmer-and-gpu-vision-with-ram-offload.md), [ADR-0123](../decisions/ADR-0123-one-quantization-per-model.md)) |

Moving the models ([ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)): `jarvis-models` implements the core's `ModelsRelocation` port as `DiskModelsLocation` (`relocate.rs`, `relocate/check.rs`, `relocate/copy.rs`, `relocate/io.rs`). It reads the current folder's size and free space, checks a destination (absolute, ending in `Jarvis/models`, outside Jarvis's data and installation folders and the current folder, writable, enough room for the files it does not hold yet plus `RESERVE`, no symbolic link and no different file of the same name), copies every file except `.lock` through a `.part` file then a no-overwrite rename after verifying its SHA-256, and holds the source `.lock` for the whole copy. `copy` reports bytes on a progress callback, honours its cancel token at each block, leaves a destination file with the same name and SHA-256 untouched, and deletes the files it placed when it is cancelled or fails. `cleanup` runs at the next start on `previousModelsFolder`: files identical in the current folder are deleted from the old one, then empty folders, including `.lock`; other files stay. `jarvis-models fetch` without `--dest` reads `models-folder.txt` from the data folder first, else `<data>/models/`.
| Vision | The model's `mmproj` projector, used for screen captures (no separate OCR), kept on the GPU (`--mmproj-offload`), each image read in the visual tokens of « Lecture de l'écran » (`--image-max-tokens`: 1,280 « Précise » by default on GPU, 512 « Rapide »); a change starts the server again ([ADR-0117](../decisions/ADR-0117-muse-glimmer-and-gpu-vision-with-ram-offload.md)) |
| Context | 32,768 tokens |
| KV cache | `q8_0`, flash attention on |
| GPU layers | llama-server defaults (`-ngl auto`, `--fit on`, `--op-offload`, 1,024 MiB left free) plus `--moe-cache-fit` (`--moe-cache-cpu-share 0`): every layer sits on the GPU when it fits; when a model exceeds free VRAM, dense layers or MoE experts automatically offload to system RAM while vision, KV cache, compute and the dynamic MoE cache stay on the GPU ([ADR-0117](../decisions/ADR-0117-muse-glimmer-and-gpu-vision-with-ram-offload.md)) |
| Access | A random API key per launch, through `LLAMA_API_KEY`, never on the command line, on disk or in logs |
| Start | Ready when `/health` answers 200, within 120 s (spec target: cold start under 60 s) |
| Supervision | `/health` every 10 s; 3 failed checks in a row or a process exit: restart; 3 restarts, then `down`; the count starts again after 10 min without trouble |
| Output | The error output, where llama.cpp logs, is read so the pipe never fills. Only the lines of `server_log`'s closed list reach the log, target `llama_server`: CUDA devices, `--fit`'s projection and decision, layers offloaded, buffer sizes, a failed GPU allocation, each answer's speeds; any other line may quote a request (ADR-0088). The launch sets their shape (`--log-prefix --no-log-timestamps --log-colors off`). The last error line ends the `down` reason shown in the HUD, the logs get the exit status (ADR-0013) |
| Process | Through `process-wrap` ([ADR-0017](../decisions/ADR-0017-reuse-libraries-for-sse-and-processes.md)). Windows: a job object; llama-server and what it starts die with Jarvis, even a crashed one; no console window. Linux: its own process group, killed on drop or `kill`, and right after llama-server exits, so nothing it started outlives it; the kernel kills llama-server when Jarvis dies, even crashed (`PR_SET_PDEATHSIG`, set from a starting thread that lives as long as Jarvis). macOS: its own process group, killed as on Linux; after a killed or crashed Jarvis, llama-server keeps running, and its memory, until killed by hand. No console window to hide on Linux and macOS ([ADR-0020](../decisions/ADR-0020-llama-server-kill-on-linux-and-macos.md)) |
| Profiles | Standard and light (GPU under 16 GB), switchable without restart |
