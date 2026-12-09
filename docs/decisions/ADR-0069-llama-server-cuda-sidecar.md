# ADR-0069: The release ships the CUDA build of llama-server as a sidecar

- Status: Proposed
- Date: 2026-12-09
- Ticket: JAR-252 (JAR-35 builds the release, JAR-62 / ADR-0022 point 4 looks for the program)

## Context

[ADR-0022](ADR-0022-composition-root.md) point 4 says Jarvis starts `llama-server` from beside its executable, where Tauri puts a sidecar, and leaves the shipping to the release. Neither `tauri.conf.json` nor `release.yml` did it: an installed Jarvis found no model server and could not answer. The human decided on 2026-12-09 for the build to ship: **CUDA**, with NVIDIA's runtime files next to it if NVIDIA's terms allow it, a clear message on a computer with no NVIDIA card or an old driver, and Vulkan later.

## Decision

- **The build.** llama.cpp **b13098** (2026-12-09), `llama-b13098-bin-win-cuda-12.4-x64.zip`, and the `cudart-llama-bin-win-cuda-12.4-x64.zip` its releases publish for the same CUDA version. CUDA 12.4 rather than 13.5: the 13 line drops the older GPU generations, and 12.4 asks for the Windows driver **551.61** (NVIDIA CUDA 12.4.0 release notes, table 3), older than 13's. The tag is chosen half a day old, not the newest. Both archives are pinned by the SHA-256 their release publishes; the same digests were measured on the files downloaded here (`40c89baee4527e60255b8d58d7ebe471c86ddbfac220e85d9ce7815ec3762c48`, `8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6`).
- **Download and staging**: `.github/scripts/llama-server.mjs`, like the ONNX Runtime DLL (ADR-0025, JAR-178): download, check, extract only the files the application needs. In the llama.cpp archive that is the launcher `llama-server.exe` (10 kB: it loads `llama-server-impl.dll`), the llama and ggml libraries, the CUDA backend, the CPU backends it falls back on, `mtmd.dll`, the OpenMP runtime and its license; none of the other tools. From the cudart archive, the three files of Attachment A: `cudart64_12.dll`, `cublas64_12.dll`, `cublasLt64_12.dll`.
- **Where it goes.** The launcher is staged as `binaries/llama-server-x86_64-pc-windows-msvc.exe` (`externalBin`), the rest as `resources`, mapped to flat names so the installer writes them **next to the executable**, where Windows looks for a DLL. `tauri.conf.json` names none of it: the release step adds `bundle.externalBin` and `bundle.resources` to the same `--config` file as the updater's keys (JAR-36), in its own step, so the CI builds of a pull request, which have no such files, still build. A test checks that the three configuration files never name the sidecar.
- **Finding it.** Unchanged: `llama-server` next to the executable, or `JARVIS_LLAMA_SERVER` in a development build. A test holds the name and the folder. A missing program says to reinstall Jarvis.
- **A card or a driver that cannot run it.** The CUDA runtime ships, so only the NVIDIA driver is the machine's. llama-server loads its backends as libraries: with no NVIDIA driver it may start on the CPU backends, slowly, and when it exits while loading, `jarvis-model` recognizes the Windows loader statuses (`0xc0000135`, `0xc000007b`, `0xc0000142`) and the CUDA driver lines of its last error line, and puts a sentence in the `down` reason shown by the HUD: the NVIDIA driver is missing or too old, version 551.61 or later is needed. The error line itself still reaches only that reason, never a log (ADR-0013).
- **Licenses.** llama.cpp is MIT. Its archive carries no copy of the license: `notices/llama-server-NOTICE.txt` holds the text of the repository's `LICENSE` at b13098, and the installer writes it next to the program, with the LLVM OpenMP license the archive does carry. NVIDIA's *License Agreement for NVIDIA Software Development Kits* (CUDA Toolkit EULA, https://docs.nvidia.com/cuda/eula/index.html): **section 1.1.1** grants the right to distribute the portions the Agreement identifies as distributable; **Attachment A** (section 2.6 of the CUDA Toolkit Supplement) lists the CUDA Runtime (`cudart.dll`) and the CUDA BLAS library (`cublas.dll`, `cublasLt.dll`), "including certain variations of these files that have version number or architecture specific information embedded in the file name" (`cudart64_12.dll` is the example it gives); **section 1.1.2** asks that the application has material additional functionality beyond them, that only it accesses them, and that its terms are consistent with the Agreement. The notice says so. `deny.toml` is about Cargo dependencies and does not see these files.
- **Linux.** The AppImage ships no model server yet: llama.cpp's Ubuntu builds are made on 24.04 (a newer glibc than the 22.04 runner that builds the AppImage), so they are not a simple addition. A Linux build still needs `JARVIS_LLAMA_SERVER`. A follow-up when Linux is shipped to users.

## Consequences

- **The installer is large.** `ggml-cuda.dll` is 812 MB and `cublasLt64_12.dll` 474 MB unpacked (1.45 GB of files); the installer and the update artifact the updater downloads will be several hundred MB, and every update carries them again. The NSIS installer is limited to 2 GB and a GitHub release asset to 2 GiB. Not measured here: the first release build gives the figure. If it is too big, the levers are the CPU or Vulkan build for the first beta, or a download at first start like the models (ADR-0047).
- A card older than the 12.4 support, or a driver older than 551.61, reaches the HUD with a sentence rather than a silent crash; a CPU fallback with no exit is not detected and is only slow. A check of the devices before the first start (`llama-server --list-devices`) is a follow-up.
- Jarvis's own terms must stay consistent with NVIDIA's Agreement (section 1.1.2): the human reads them before a release goes public (JAR-35's draft Release stays a draft until then).
- The pin moves by changing `RELEASE` in the script and its test, with the new digests measured on the downloaded files.
- Nothing here installed the release on a clean machine: the criterion « an installer starts llama-server on a computer that never had Jarvis » is verified by running the first release, not by this change.

## Considered and rejected

- **Vulkan or the CPU build first.** Smaller and more portable, but the human chose CUDA for the machine the beta runs on; Vulkan stays for later.
- **CUDA 13.5.** Smaller archives, a newer driver required and fewer card generations.
- **Not shipping the CUDA runtime** and asking for a CUDA Toolkit install: a clean machine would fail to start.
- **Naming the sidecar in `tauri.conf.json`**: every CI Tauri build would then need the 770 MB download, or fail without it.
