# Research

Open leads, not commitments. Settled choices move to [decisions/](../decisions/); the built system is described in [architecture.md](../architecture.md).

Research started on 2026-12-02 and was checked against primary sources (official docs, repository READMEs, crate pages). Crates move fast: re-check a lead when its ticket starts.

| Mark | Meaning |
|---|---|
| ✅ | Confirmed by a primary source |
| 🧪 | **Prototype before committing**: not confirmed, or depends on our setup |
| ⚠️ | Watch out |

| File | Tickets |
|---|---|
| [core-and-model.md](core-and-model.md) | JAR-5 to JAR-11 |
| [multi-os-port.md](multi-os-port.md) | JAR-39 |
| [voice.md](voice.md) | JAR-12 to JAR-16 |
| [clock.md](clock.md) | JAR-129: a manual clock that steps the voice and bench threads, the crates checked, the prototype |
| [vad-bench.md](vad-bench.md) | JAR-84: speech detection bench, Silero v5, Silero v6, TEN VAD |
| [stt-bench.md](stt-bench.md) | JAR-85: streaming speech recognition measured on CPU |
| [s2-voice-chain.md](s2-voice-chain.md) | JAR-42, JAR-88: summary of the S2 spike, the chain proposed, the gap with ENF-01, the English voice options |
| [voice-chain-synthetic.md](voice-chain-synthetic.md) | JAR-139: the whole voice chain on the real models through a file microphone, synthetic speech: wake rate, WER, delays, « stop », false wakes; estimates to replace with JAR-117, JAR-118 and JAR-91 |
| [english-voice.md](english-voice.md) | JAR-123: English voices without a GPL phonemizer, their lexicons and licenses, Kokoro measured |
| [voice-pocket.md](voice-pocket.md) | JAR-123: Kyutai's Pocket TTS chosen for French and English, its licenses, why not through sherpa-onnx, measured on the reference machine |
| [wakeword-data.md](wakeword-data.md) | JAR-89: training data of the « Jarvis » wake word, sources and licenses, CPU cost of openWakeWord's features |
| [plugins.md](plugins.md) | JAR-23 to JAR-34 |
| [distribution.md](distribution.md) | JAR-3, JAR-35 to JAR-37 |

## Reference projects

Only Handy is an established project. The others are early, single-author repositories: useful to read, not to depend on.

| Project | Maturity | What is useful |
|---|---|---|
| [Handy](https://github.com/cjpais/Handy) | ~41k ⭐, MIT | Offline speech-to-text in Tauri 2. Rust does transcription, shortcuts and paste; the frontend only displays. Uses its own crates (`transcribe-cpp`, `handy-recorder`, `earshot` for VAD). |
| [local-jarvis](https://github.com/Sycatle/local-jarvis) | 6 ⭐, alpha | Closest concept: Rust workspace, wake on "Jarvis" with openWakeWord, Whisper, Qwen2.5, Kokoro TTS. Linux only. |
| [keel-desktop](https://github.com/olivermikkola/keel-desktop) | 1 ⭐, MIT | Tauri 2 + llama.cpp. `keel-core`: agent loop, tools, sessions, stdio MCP, staged approvals. |
| [localwhisper](https://github.com/CYTE-LAB/localwhisper) | 3 ⭐, MIT | Tauri + whisper-rs + a llama.cpp binding in one process. |
| [Fono](https://fono.page/) | GPL-3.0, repo not checked | Single binary: wake phrase, whisper.cpp, llama.cpp, TTS. Windows marked experimental. |
