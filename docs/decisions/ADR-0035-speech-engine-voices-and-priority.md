# ADR-0035: The speech engine: voices declared in `models.lock`, one per language, voice threads raised per system

- Status: Accepted (2026-12-06)
- Date: 2026-12-06
- Ticket: JAR-99
- Builds on: [ADR-0034](ADR-0034-voice-models.md) (proposed: the voice threads above other programs), [ADR-0032](ADR-0032-speech-synthesis-voices.md) (proposed): Coqui VITS CSS10 for French, the English voice open, 2 threads, `min_sentence_chars` 0, voice threads above other programs

## Context

JAR-99 builds the engine behind `jarvis-voice`'s `TtsEngine` port. The ticket asks for a catalog of voices per language, the choice from `CoreSettings.voices` changed without a restart, and a voice warmed up at start. ADR-0032 chose the French voice and left the English one open: the engine must not name an English voice in code, and a language without a voice must not be spoken by another language's voice. ADR-0032 also asks that the synthesis and playback threads run above other programs: under `stress-ng --cpu 4` at the same priority, Coqui's first sound was 377 ms; with the load niced to 10, 145 ms.

## Decision

1. **The catalog is `models.lock`.** A model Jarvis speaks with has a `[models.voice]` table: `lang`, `engine` (`vits`, the only sherpa-onnx engine Jarvis runs without a GPL phonemizer) and `speaker`. `jarvis-models` reads it (unknown language, engine or field refused); `jarvis-voice`'s `VoiceCatalog::from_manifest` lists those models with their folder `<models>/<id>/`. Only `vits-coqui-fr-css10` has one today: English has no voice until one is chosen. Adding a voice is a manifest entry, not code.
2. **One voice per language, never a fallback across languages.** The voice of a language is the one `CoreSettings.voices` names, else the language's first voice in the manifest. A choice that names no voice (`UnknownVoice`) or a voice of another language (`WrongLanguage`) is refused. A language with no voice in the catalog gets `TtsError::NoVoice` at synthesis.
3. **A voice change does not stop speech.** `Voices` (the engine given to the `Speaker`) reads the voices in use from an `arc_swap::ArcSwap` snapshot; its `VoiceSwitch` checks the choices first, loads and warms up only the voices not already in use, then swaps. A refused choice or a voice that fails to load changes nothing. Two switches at once apply one after the other (a mutex held from the check to the swap; nothing waits on it but another switch). The switch keeps the voices it replaced until the next one, so a model (about 67 MB with its runtime) is freed on a switch's thread, not on the synthesis thread between two sentences (EF-04).
4. **At start, each language loads on its own**: a choice that names an unknown voice is refused, but a voice that fails to load or warm up (a model not downloaded yet, before the first-run download of JAR-37) leaves only its language without a voice, listed in `StartedVoices::unavailable`; the other languages speak.
5. **Warm-up**: each voice synthesizes a short sentence of its language into memory as it loads, so the first answer does not pay for the model's first run.
6. **`jarvis-models` without its downloads.** Its downloader moved behind a default feature, `download` (reqwest, tokio, bzip2, tar…); `jarvis-voice` depends on it with `default-features = false` and only reads the manifest.
7. **Voice threads raised, one module per system** (`jarvis-voice/src/priority/`, behind the `ThreadPriority` trait), as far as the system lets a program without administrator rights:
   - **Windows**: `SetThreadPriority(THREAD_PRIORITY_ABOVE_NORMAL)`, through `thread-priority`. A raised thread also puts the whole process at the high quality of service (`SetProcessInformation(ProcessPowerThrottling)`, the execution speed mechanism chosen and turned off, through `windows-sys`): Windows otherwise sets the level of a process that owns a window from that window, medium visible without the focus, low minimized or covered, with a lower processor frequency ([Quality of Service](https://learn.microsoft.com/en-us/windows/win32/procthread/quality-of-service)). The installed Pocket voice (f32) synthesizes a sentence at 1.03 to 1.7 times real time on a Ryzen 9 in focus, by Jarvis's own log, so a Jarvis on another screen than the window in use would speak slower than it plays. The level is the process's, so the threads ONNX Runtime and the synthesis start keep it too. A test raises a thread and reads the process's throttling back from the system.
   - **Linux**: nice −10 (`VOICE_NICE`), through `rustix`: 10 steps above a program at the default 0, the gap ADR-0032 measured. A thread with `CAP_SYS_NICE` sets it itself; otherwise it asks rtkit over D-Bus (`org.freedesktop.RealtimeKit1.MakeThreadHighPriority`, as PipeWire does, which [ADR-0034](ADR-0034-voice-models.md) asks for), through the `dbus` crate the Secret Service store already links, with libdbus's default timeout of 25 s (a missing rtkit or bus answers at once); without rtkit, it takes what `RLIMIT_NICE` allows (`20 − limit`, `getrlimit(2)`), which is nothing at the usual limit of 0, and stays at its nice value. That is logged at `info`, not an error: Jarvis still speaks, later under load. With autogroup on (`sched(7)`) a nice value only weighs within the session's group, so a program started from another session keeps its share (ADR-0034's report).
   - **macOS**: `pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE)`, the class Apple gives to work the user waits on, open to any program, through `libc`.
   The synthesis and playback threads of the `Speaker`, and the thread that loads and warms up voices, raise themselves when they start. A test raises a thread and reads its priority back from the system: Windows `ABOVE_NORMAL`, macOS `USER_INTERACTIVE`, Linux the nice value its capability and `RLIMIT_NICE` allow, or −10 from rtkit; another thread keeps its own. rtkit's success is not tested: neither this machine (a container) nor the CI runners run it.
8. **Threads ONNX Runtime starts.** With 2 threads, ONNX Runtime runs the model on the calling thread and one of its own. Linux keeps the nice value per thread and a new thread inherits its creator's (`sched(7)`), so voices are loaded on the raised loading thread: the runtime's thread inherits on Linux. On Windows a new thread starts at `THREAD_PRIORITY_NORMAL` (`CreateThread`'s documentation), so only the calling thread is raised; on macOS, not verified. sherpa-onnx 2.0.3 offers no hook to raise them.

## Alternatives rejected

- **`thread-priority` 3.1** (MIT) on Linux and macOS: it has no QoS class on macOS (it calls `pthread_setschedparam`, which takes a thread out of QoS), does not read `RLIMIT_NICE`, and maps a 0–100 scale to nice values. `rustix` (already locked) covers Linux without `unsafe`, and macOS takes two system calls with their `SAFETY` notes. On Windows it sets the thread's priority without `unsafe` of Jarvis's own; it has no process quality of service, which `windows-sys` gives. `qos-threads` 0.1 is young and little used.
- **The bench's sherpa adapter** (`jarvis-bench/src/tts/sherpa.rs`): kept for the bench, which also measures Pocket TTS and Supertonic; the production engine runs only the engines of `models.lock`.

## Consequences

- ADR-0034 leaves open whether the synthesis threads go above llama-server, to be measured by JAR-118 first; JAR-99 raises them as ADR-0032 (decision 4) and the ticket's brief ask. If JAR-118 finds that it stretches the gaps, the `Speaker` stops raising them.

- `CoreSettings.voices` holds model ids of `models.lock`; its doc no longer names Piper.
- The shell wires `Voices` and `VoiceSwitch` in the voice link (JAR-15, JAR-16): `Voices::start` and `VoiceSwitch::select` block for seconds and run off the async threads; `configure` calls `select` on `settings.changed`.
- When an English voice is chosen, it is a `[models.voice]` entry with `lang = "en"`; Supertonic would also need its engine in `VoiceEngine` and the loader.
- On a Linux desktop without rtkit, `CAP_SYS_NICE` or a raised `RLIMIT_NICE` the voice threads keep nice 0: ADR-0032's gain under load holds on Windows and macOS, and on Linux only where the limit allows.

## Sources

- [`SetThreadPriority`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setthreadpriority), [`CreateThread`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createthread).
- [rtkit](https://gitlab.freedesktop.org/pipewire/rtkit) (`org.freedesktop.RealtimeKit1`); libdbus `DBUS_TIMEOUT_USE_DEFAULT`.
- [`setpriority(2)`](https://man7.org/linux/man-pages/man2/setpriority.2.html), [`getrlimit(2)`](https://man7.org/linux/man-pages/man2/getrlimit.2.html) (`RLIMIT_NICE`), [`sched(7)`](https://man7.org/linux/man-pages/man7/sched.7.html).
- Apple, [Prioritize Work with Quality of Service Classes](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/EnergyGuide-iOS/PrioritizeWorkWithQoS.html); `pthread/qos.h` in [libpthread](https://github.com/apple-oss-distributions/libpthread).
- `thread-priority` 3.1.1 sources (`unix.rs`, `windows.rs`); `rustix` 1.1.6 (`process/priority.rs`, `process/rlimit.rs`).
