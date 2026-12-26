# ADR-0125: CUDA and Vulkan ship together, and llama-server's own device list says which card a launch takes

- Status: Proposed
- Date: 2026-12-23
- Ticket: JAR-509
- Completes [ADR-0070](ADR-0070-llama-server-cuda-sidecar.md) (« Vulkan later », « a check of the devices before the first start »)

## Context

The installer ships llama-server's CUDA build alone: on a computer with an AMD card the model runs on the processor, and the journey says there is no card. With `ggml-vulkan.dll` of the same release beside it, llama-server finds an RX 6800 XT (JAR-509: 1,510 tokens/s read and 124 written on Vulkan, Qwen3.5 4B Q4_K_M). It also finds the graphics chip in the processor, which announces the machine's memory as its own, and an NVIDIA card twice, once per backend. Something has to choose.

## Decision

- **One bundle.** The release adds `ggml-vulkan.dll`, and only that, from `llama-b13551-bin-win-vulkan-x64.zip`, pinned by its SHA-256. The libraries both archives hold (`ggml-base.dll`, `ggml.dll`, `llama.dll`, `llama-server-impl.dll`, `llama-server.exe`) are the same to the byte at b13551, so one copy serves both backends. The file is 8.5 MB, about 1.9 MB compressed with xz.
- **llama-server is asked, once.** `llama-server --verbose --list-devices` names what it can compute on, so Jarvis and the server never disagree on a card, and no card is chosen by its name. `--verbose` comes first: Vulkan then writes `uma: 1` for a device that shares the machine's memory, under the number the list gives it (`ggml_vk_print_gpu_info`). The answer is kept for the life of Jarvis. The journey and the first launch share it, whichever asks first; a failure is not kept.
- **The backend is a type** (`GpuBackend`), never a word in the card's name.
- **« Automatique »** takes the dedicated card with the most memory, CUDA before Vulkan, then the first listed. The memory is compared in whole GiB: both backends report one NVIDIA card a few MiB apart, which must not decide. A chip that shares the machine's memory is never taken alone: its memory says nothing of the model it can run. A driver that computes on the processor (llvmpipe) counts as such a chip.
- **What the log does not say is unknown, never dedicated** (`DeviceMemory`: shared, unknown, dedicated). The `uma` line is a debug line of llama.cpp, which a new version may word differently: the chip's amount, the machine's memory, would then beat a real card. A device of unknown memory never beats a known card, and the journey sizes no model on it. When « Automatique » finds no known card but an unknown one, no `--device` is given: llama-server knows its devices' types and takes a card before a graphics chip. « Vulkan », asked for by the user, still takes the largest unknown one.
- **A choice made while a model loads is launched after it.** The launch in progress has read its settings already and a second switch is refused, so when it ends the server's last launch is compared with the settings given since (`ModelServer::launched_with_other_settings`), and another start follows when they differ. A choice taken back meanwhile starts nothing. As for « Contexte » (ADR-0141), a choice made during an answer is launched after it, and none starts during a models folder move: one given up launches it then.
- **The user chooses** in « Réglages, Modèle », « Carte graphique » (`CoreSettings::graphics`): Automatique, CUDA, Vulkan, Processeur. CUDA and Vulkan are preferences: with no such card the launch is « Automatique »'s, so a card removed never leaves Jarvis without a model. Vulkan takes a chip that shares memory when there is no other card. An NVIDIA card this CUDA build has no code for (before the RTX 20 series, ADR-0070) runs once the user chooses Vulkan: CUDA may still list it, and « Automatique » then takes CUDA. Not tried on such a card.
- **On « Processeur », « Contexte » Automatique is 32k** ([ADR-0141](ADR-0141-context-size-chosen.md)): the card's memory holds none of the model.
- **`--device` is always given** once the list is known, `none` for the processor. The vision projector follows it, to the processor too, whatever `--mmproj-offload` says (`common/arg.cpp`). When the list cannot be read within 10 s, or holds only a backend Jarvis does not ship, or no card is known as above, no `--device` is given and llama-server chooses, as before.
- **`CUDA_DEVICE_ORDER=PCI_BUS_ID`** for the list and the server, so `CUDA1` is NVML's card 1.
- **The telemetry reads the card the server is on.** With CUDA, NVML at that number. With Vulkan on Windows, the system's own counters through WMI (`wmi`): the server's process gives the card's LUID, the adapter's counter its used memory, the engines' its load, the busiest engine as the Task Manager counts it. On Linux, a card Vulkan computes on is read from the kernel's counters: the AMD card with the most memory, which is a guess on a machine with two. Windows' counters are read off the ticks at most every 5 s, one reading at a time: a slow WMI never holds a tick.

## Rejected

- **DXGI and PDH** for the telemetry: `unsafe` calls where a safe library does the work, and PDH's counter names change with the system's language.
- **The used memory of the process's own counter**: Microsoft says the GPU counters per process can be wrong. It serves only to find the card.
- **Choosing one exact card in the settings**: a list that changes with the machine, for the rare computer with two cards of one backend. « Automatique » takes the larger.
- **An environment variable**: a user of the installer cannot set one from Jarvis.
- **ROCm**: a much larger runtime, for the cards Vulkan already runs.

## Consequences

- `PROTOCOL_VERSION` is 71: `NvidiaCard` becomes `GraphicsCard` with its `backend`, `CoreSettings` has `graphics`.
- `telemetry.tick` carries `gpuName`, the name of the card whose load it gives, never the card « Automatique » would take: the two differ once the user chooses. It is absent when the card is read from Linux's sysfs, which gives no name, and on macOS.
- The first launch waits for the list, a run of llama-server that loads no model, 10 s at most. So does the rest of the start (plugins, connections, voice), which follows the reading of the machine. A setting changed meanwhile is followed.
- **One card per launch.** Without `--device`, llama-server spreads a model over every dedicated card (`llama_prepare_model_devices`). With it, a machine with two uses one, and a model larger than that card goes to the computer's memory. The catalogue's tiers and the telemetry count one card.
- The journey reads the machine once, at start. When that first list fails, it says there is no card and proposes the smallest model until Jarvis starts again, even if the launch, which asks again, finds the card.
- An NVIDIA card whose driver is too old for CUDA is listed by Vulkan alone and runs with it; the journey still asks for the update, the driver's version coming from NVML when both name the same card.
- `wmi` is a new Windows dependency (MIT or Apache-2.0), without its default features. Its connection sets the process's default COM security when nothing set it before.

## Measured

On an RX 6800 XT beside the graphics chip of a Ryzen 7 7800X3D, Windows 11, llama.cpp b13551's Vulkan build, the 4 GB profile, a development build, one answer each while the computer was also compiling:

- « Automatique » takes the RX 6800 XT (`Vulkan0`), not the chip (`Vulkan1`), and comes back to it after « Processeur ».
- 76 and 88 tokens/s on short answers, up to 116 on a long one; about 12 on « Processeur ».
- The server holds 4,349 MiB of the card, 1 MiB on « Processeur » (read from Windows, not from Jarvis).
- On a long answer, the footer shows 92 to 94 % of load and Windows' own counter 92 to 95 %. An answer shorter than the 5 s between two readings can end before its load is shown.

## Not measured

The bundle on a real NVIDIA card, a machine with several dedicated cards, the vision projector on Vulkan, the used memory Jarvis reads through WMI against Windows' (the HUD does not show it), the installed build with the packaged `ggml-vulkan.dll`, and the installer's size.

## Sources

- llama.cpp b13551: [`common/arg.cpp`](https://github.com/ggml-org/llama.cpp/blob/b13551/common/arg.cpp), [`ggml-vulkan.cpp`](https://github.com/ggml-org/llama.cpp/blob/b13551/ggml/src/ggml-vulkan/ggml-vulkan.cpp), [release](https://github.com/ggml-org/llama.cpp/releases/tag/b13551)
- [CUDA environment variables](https://docs.nvidia.com/cuda/cuda-programming-guide/05-appendices/environment-variables.html)
- [GPU process memory counters report wrong values](https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/gpu-process-memory-counters-report-wrong-value)
- [`wmi`](https://docs.rs/wmi/0.18)
