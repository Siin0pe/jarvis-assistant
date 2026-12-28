# Research

Research notes: open leads, and the measures and sources the decisions cite. They are not commitments. A settled choice is an ADR in [decisions/](../decisions/), and these notes do not repeat it; the built system is described in [architecture.md](../architecture.md).

Each lead was checked against primary sources (official docs, repository READMEs, crate pages) on the date its note gives. Crates move fast: re-check a lead when its ticket starts.

| Label | Meaning |
|---|---|
| Confirmed | Confirmed by a primary source |
| To prototype | Not confirmed, or depends on Jarvis's setup: prototype before relying on it |
| Caution | A limit or a risk to keep in mind |
| Rejected | Checked and not used, with the reason |

| File | Tickets |
|---|---|
| [core-and-model.md](core-and-model.md) | JAR-5 to JAR-11 |
| [multi-os-port.md](multi-os-port.md) | JAR-39 |
| [voice.md](voice.md) | JAR-12 to JAR-16 |
| [clock.md](clock.md) | JAR-129: a manual clock that steps the voice and bench threads, the crates checked, the prototype |
| [vad-bench.md](vad-bench.md) | JAR-84: speech detection bench, Silero v5, Silero v6, TEN VAD |
| [stt-bench.md](stt-bench.md) | JAR-85: streaming speech recognition measured on CPU |
| [s2-voice-chain.md](s2-voice-chain.md) | JAR-42, JAR-88: summary of the S2 spike, the chain measured, the gap with ENF-01, the English voice options |
| [voice-chain-synthetic.md](voice-chain-synthetic.md) | JAR-139: the whole voice chain on the real models through a file microphone, synthetic speech: wake rate, WER, delays, « stop », false wakes; estimates to replace with JAR-117, JAR-118 and JAR-91 |
| [english-voice.md](english-voice.md) | JAR-123: English voices without a GPL phonemizer, their lexicons and licenses, Kokoro measured |
| [voice-pocket.md](voice-pocket.md) | JAR-123: Kyutai's Pocket TTS for French and English ([ADR-0042](../decisions/ADR-0042-pocket-tts-voices.md)): its licenses, why not through sherpa-onnx, measured on the reference machine |
| [stt-models.md](stt-models.md) | JAR-419: the recognition models to choose from, French and English on two threads: Nemotron's exports, Canary 180M Flash and Parakeet TDT 0.6B v3 as a second pass |
| [wake-by-transcript.md](wake-by-transcript.md) | JAR-91: the wake on « Jarvis » read in Nemotron's transcript, `blank_penalty`, the synthetic measure |
| [plugins.md](plugins.md) | JAR-23 to JAR-34 |
| [connections.md](connections.md) | JAR-394: Google's MCP servers for Agenda and Gmail, their scopes, Google's verification and quotas, the steps the user follows; the Outlook servers read and the one chosen |
| [distribution.md](distribution.md) | JAR-3, JAR-35 to JAR-37 |
| [smart-home.md](smart-home.md) | JAR-535: Home Assistant and its MCP server against one API per brand, what stays at home, locks and alarms |
| [keyboard-and-silent-use.md](keyboard-and-silent-use.md) | JAR-575: every screen with the keyboard alone and with the sound off |
| [music.md](music.md) | JAR-534: the media controls of the system against Spotify's API |

## Reference projects

Projects read for ideas; Jarvis depends on none of them. Stars as counted when checked.

| Project | Stars, license | What is useful |
|---|---|---|
| [Handy](https://github.com/cjpais/Handy) | about 41,000, MIT | Offline speech-to-text in Tauri 2. Rust does transcription, shortcuts and paste; the frontend only displays. Uses its own crates (`transcribe-cpp`, `handy-recorder`, `earshot` for VAD). |
| [local-jarvis](https://github.com/Sycatle/local-jarvis) | 6, alpha | Closest concept: Rust workspace, wake on "Jarvis" with openWakeWord, Whisper, Qwen2.5, Kokoro TTS. Linux only. |
| [keel-desktop](https://github.com/olivermikkola/keel-desktop) | 1, MIT | Tauri 2 + llama.cpp. `keel-core`: agent loop, tools, sessions, stdio MCP, staged approvals. |
| [localwhisper](https://github.com/CYTE-LAB/localwhisper) | 3, MIT | Tauri + whisper-rs + a llama.cpp binding in one process. |
| [Fono](https://fono.page/) | GPL-3.0, repository not checked | Single binary: wake phrase, whisper.cpp, llama.cpp, TTS. Windows marked experimental. |
