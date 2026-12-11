# Model server

`jarvis-model` and `jarvis-models`: llama-server, its requests and the installed models.

## Model server

Status: **built** in `jarvis-model` (JAR-5) for starting and supervising the server ([ADR-0013](../decisions/ADR-0013-model-server-supervision.md));
profile switching is built in `jarvis-core` (`ProfileManager`, JAR-43, [ADR-0018](../decisions/ADR-0018-profile-manager.md)), the active profile kept in `config.toml` through `ConfigStore`; the chat client is `LlamaClient` (JAR-44).
Model choices from spec §6.3, to be confirmed by the S1 spike (JAR-41).

The `down` state is announced and can be left while Jarvis runs (JAR-202, built).
`relay_model_health` publishes `model.health` as before, and when the server passes to `down` it also publishes one notice, in the answers' language, said aloud like the other model notices: the local model is down, choose its profile again.
Not during a profile switch, which goes back to the previous model and tells its own failures. The transition is read from the state relayed before, so an unchanged `down` says it once.
There is no automatic start once `down` (ADR-0013): `profile.select` of the active profile starts the server again on that profile when its state is `down`, in the background and under the one-switch-at-a-time rule, and does nothing otherwise;
a start that fails says so with a notice. The HUD's model screen cannot yet choose the profile already active: until it can, only another client of the core can restart the server.

| Setting | Value |
|---|---|
| Server | llama-server, started and supervised by `LlamaServerManager` (`ModelServer` trait), listening on 127.0.0.1 only, `--jinja`, no web UI |
| Binary | Given to the manager by the shell: `llama-server` next to the Jarvis executable, where Tauri puts a sidecar (shipped by JAR-252: the CUDA build, [ADR-0070](../decisions/ADR-0070-llama-server-cuda-sidecar.md)), or `JARVIS_LLAMA_SERVER` in a development build (JAR-62) |
| Model | Qwen3.8-27B GGUF, Q3_K_M (Q4_K_M to compare); files named in the profile, inside `<data>/models/` |
| Vision | The model's `mmproj` projector, used for screen captures (no separate OCR) |
| Context | 32,768 tokens |
| KV cache | `q8_0`, flash attention on |
| GPU layers | llama-server defaults (`-ngl auto`, `--fit on`): all on the GPU when they fit, partial offload otherwise |
| Access | A random API key per launch, through `LLAMA_API_KEY`, never on the command line, on disk or in logs |
| Start | Ready when `/health` answers 200, within 120 s (spec target: cold start under 60 s) |
| Supervision | `/health` every 10 s; 3 failed checks in a row or a process exit: restart; 3 restarts, then `down`; the count starts again after 10 min without trouble |
| Output | Read so the pipes never fill, never logged; the last error line ends the `down` reason shown in the HUD, the logs get only the exit status (ADR-0013) |
| Process | Through `process-wrap` ([ADR-0017](../decisions/ADR-0017-reuse-libraries-for-sse-and-processes.md)). Windows: a job object; llama-server and what it starts die with Jarvis, even a crashed one; no console window. Linux: its own process group, killed on drop or `kill`, and right after llama-server exits, so nothing it started outlives it; the kernel kills llama-server when Jarvis dies, even crashed (`PR_SET_PDEATHSIG`, set from a starting thread that lives as long as Jarvis). macOS: its own process group, killed as on Linux; after a killed or crashed Jarvis, llama-server keeps running, and its memory, until killed by hand. No console window to hide on Linux and macOS (JAR-49, [ADR-0020](../decisions/ADR-0020-llama-server-kill-on-linux-and-macos.md)) |
| Profiles | Standard and light (GPU under 16 GB), switchable without restart (JAR-43) |
