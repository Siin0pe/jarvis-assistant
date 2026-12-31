# Architecture: overview and crates

This page describes how Jarvis fits together. Each part says whether it is **built** or **planned**.
The detailed requirements live in the project specification ("Jarvis — Cahier des charges", referred to as the *spec*, with its section numbers). The Linear tickets (team JAR) are the most up-to-date plan: when they differ from the spec, the tickets win.

The other parts are listed in the [index](../architecture.md).

## Overview

One desktop application, `jarvis-shell` (Tauri 2), for Windows (the reference platform), with Linux being ported ([ADR-0014](../decisions/ADR-0014-windows-linux-macos.md)) and macOS kept portable by design but neither built nor tested ([ADR-0069](../decisions/ADR-0069-macos-out-of-ci.md)), holds the core, the voice chain and the HUD.
Next to it run only:

- **llama-server** (llama.cpp), which serves the local model over HTTP ([ADR-0002](../decisions/ADR-0002-llama-server-separate-process.md));
- the **plugin servers**, built-in MCP servers launched as child processes ([ADR-0004](../decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).

```mermaid
flowchart LR
    subgraph app["jarvis-shell (one process)"]
        HUD["HUD (webview)"]
        Core["jarvis-core"]
        Voice["jarvis-voice"]
    end
    CLI["jarvis CLI"] -- "local pipe" --> Core
    HUD -- "Tauri IPC" --> Core
    Voice -- "tokio channels" --> Core
    Core -- "HTTP 127.0.0.1" --> LLM["llama-server"]
    Core -- "MCP over stdio" --> Plugins["plugin servers"]
```

Design principles (spec §5):

1. **Minimal core.** Orchestration, agent engine, permissions and plugin hosting only. No business features in the core.
2. **Depend on interfaces.** The core talks to the engine, the voice, the model server and the model through the `Engine`, `VoiceLink`, `ModelServer` and `ChatModel` traits, so each implementation can be replaced.
   `jarvis-core` depends on `jarvis-protocol` only, never on `jarvis-model` ([ADR-0015](../decisions/ADR-0015-agent-loop-ports-and-guards.md)).
3. **Process isolation.** The model and the plugins run in separate processes: a crash in one does not stop the others.
4. **Few checks, well placed.** Every tool call goes through the PermissionGate ([ADR-0007](../decisions/ADR-0007-permission-gate-and-tool-inputs.md)).
5. **Local by default.** No online model. Only web search, updates, mail and agenda reach the internet.
6. **Events rather than calls.** The core publishes typed events; the HUD and the plugins subscribe.

## Crates

16 crates in `crates/`, and the plugins under `plugins/` (`echo` is the test plugin, `files` is `jarvis.files`, `google` reaches the user's Google services, `music` drives the player already open, `office` drives Word, PowerPoint and Excel, `reminders` keeps and rings reminders, `screen` looks at the screen, `study` lays out revision sheets and exercises, `weather` reads the weather of the user's city, `websearch` searches the Web, `writing` rewrites the selected text, `outlook` reaches the user's Outlook mailbox and calendar):

| Crate | Kind | Role | Status |
|---|---|---|---|
| `jarvis-protocol` | lib | Shared types, events and traits (`Engine`, `VoiceLink`, `ModelServer`, `ChatModel`, `McpLauncher`), the Fluent catalogue loaders (`i18n`) and mocks. Source of the TypeScript bindings | Built. Mocks behind the `mock` feature |
| `jarvis-protocol-derive` | proc-macro | `#[derive(WireName)]`: an enum's variant names as serde writes them, read from its `#[serde]` attributes, so a name lives in one place (`Command::name`, `ModelHealth::kind`, `MemoryKind::as_str`…) | Built |
| `jarvis-core` | lib | Orchestrator, session manager, event bus, agent loop, sentence splitter, tool registry, permission gate, plugin host, model profiles, memory | Built: orchestrator and event bus, agent loop, sentence splitter, `ProfileManager`, permission gate, `SessionManager`, `ListenController` with its timers, plugin host and the long-term `Memory` |
| `jarvis-storage` | lib | Data folder, `config.toml` and `permissions.toml`, SQLite database of sessions, turns and memory, secrets in the system credential store, the application's logs | Built: the Windows, Linux and macOS credential stores; the logs; `HistoryStore`, the sessions' port adapter; `MemoryBank`, the memory's, with its word search |
| `jarvis-model` | lib | `LlamaServerManager`: starts (with `jarvis-process`), watches and restarts the local llama-server ([ADR-0013](../decisions/ADR-0013-model-server-supervision.md)). `LlamaClient`: streamed chat requests to it; `LocalModel`: both behind the `ChatModel` trait | Built |
| `jarvis-process` | lib | Child processes killed with their whole tree when Jarvis drops them: job object on Windows, which also covers a Jarvis killed or crashed; process group on Unix, where a killed Jarvis takes only the direct child on Linux (`PR_SET_PDEATHSIG`) and none on macOS (`dropping_the_child_kills_what_it_started`, `dies_with_jarvis`; no test holds the Windows job, a grandchild left on Linux or macOS); the error output's last line kept apart from the status, never logged | Built ([ADR-0046](../decisions/ADR-0046-plugin-servers-client.md)) |
| `jarvis-plugins` | lib | `StdioLauncher`: starts a plugin's MCP server with `jarvis-process` and speaks MCP over its stdio with `rmcp` (the `McpLauncher` port of the protocol): tools, calls with the turn id in `_meta`, cancel, notices, prepared cards (`McpSession::prepare`), home reads, crash and stop. `HttpConnector`: reaches a connection's MCP server online over Streamable HTTP and signs in in the browser (the `McpConnector` port), and keeps plugin accounts (`AccountConnector`). `McpRegistry`: reads the official MCP registry (the `ServerRegistry` port) | Built ([ADR-0046](../decisions/ADR-0046-plugin-servers-client.md), [ADR-0102](../decisions/ADR-0102-connections.md), JAR-728) |
| `jarvis-ooxml` | lib | `OOXML` for the plugins: a `ZIP` package of XML parts (a part read up to 64 MiB, a write to a temporary file, a sync and a rename), a small XML tree over `quick-xml` (a part nested past 128 levels is refused when it is parsed, proposed), the links between parts, a presentation's slides in order and their paragraph text, a `.docx` read whole or page by page by one walk, a text box once, and a new Word sheet written from blocks. Shared by the office plugin's closed files and the study plugin | Built |
| `jarvis-plugin-kit` | lib | Shared helpers of the plugin servers: the crash-safe `write_atomic` (a temporary file in the same folder, synced, kept then renamed), the plugin's `data_folder` and `serve_stdio`, the MCP server on stdin and stdout. Shared by the files, mail templates, notes, reminders, study, google and outlook plugins | Built |
| `jarvis-desktop` | lib | The computer, the same on every system: battery, sound volume read and set, applications listed and opened, windows listed, brought to the front, placed, minimized and asked to close ([ADR-0147](../decisions/ADR-0147-open-windows.md), [ADR-0149](../decisions/ADR-0149-place-and-close-windows.md)), folders opened. The system is chosen once, in `lib.rs`; `windows/`, `linux/` and `macos/` each implement the traits of `contract.rs` ([ADR-0137](../decisions/ADR-0137-one-crate-for-the-computer.md)) | Built; macOS never run on a Mac |
| `jarvis-spoken` | lib | `spoken`: a name as it is heard (lower case, no accent, « œ » and « æ » spelled out, runs of spaces, hyphens and underscores as one space), shared by the shell, files and system plugins | Built |
| `jarvis-echo` (`plugins/echo`) | lib + bin `jarvis-echo` | Test plugin, never shipped: a minimal MCP server whose tools answer, report the turn id, wait for a cancel, send a notice or crash | Built |
| `jarvis-screen` (`plugins/screen`) | bin `jarvis-screen` | Screen plugin: `screen.look { target, x, y, width, height }` captures the active window's screen, one screen or all of them, and a zone of it, returning each as an MCP image for the model's vision projector (EF-09). Read-only, its text untrusted | Built: Windows Graphics Capture through `windows-capture`; Linux and macOS capture and an interactive selector are planned |
| `jarvis-system` (`plugins/system`) | bin `jarvis-system` | Plugin `jarvis.system`: a closed list of typed commands: date and time, disks, processor, memory and battery, programs and open windows, volume read and set, an application of the system's menu or a folder opened, open windows placed, minimized or asked to close; never a shell | Built and shipped ([ADR-0092](../decisions/ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), [ADR-0149](../decisions/ADR-0149-place-and-close-windows.md)) |
| `jarvis-files` (`plugins/files`) | bin `jarvis-files` | Plugin `jarvis.files`: list, search by name, read, write (returns the diff), batch rename, move, delete (a filled folder goes to the recycle bin); off by default | Built and shipped ([ADR-0063](../decisions/ADR-0063-files-plugin.md), [ADR-0130](../decisions/ADR-0130-filled-folder-deletion.md)) |
| `jarvis-weather` (`plugins/weather`) | bin `jarvis-weather` | Plugin `jarvis.weather`: reads the weather of the city the user typed from Open-Meteo and pushes its line under the clock, with its credit link. No tool, off by default | Built ([ADR-0185](../decisions/ADR-0185-weather-pushed-by-a-plugin.md)) |
| `jarvis-outlook` (`plugins/outlook`) | bin `jarvis-outlook` | Plugin `jarvis.outlook`: reads, writes and sends the user's Outlook e-mails and manages their Outlook calendar over Microsoft Graph with the accounts linked in Connexions. Off by default | Built and shipped ([ADR-0189](../decisions/ADR-0189-outlook-over-microsoft-graph.md), [ADR-0227](../decisions/ADR-0227-outlook-is-a-plugin.md)) |
| `jarvis-google` (`plugins/google`) | bin `jarvis-google` | Plugin `jarvis.google`: lists and calls Google's Gmail, Calendar, Drive, Docs, Sheets and Slides tools on Google's MCP servers with the accounts linked in Connexions; its cards are prepared by the plugin, and its calendar line is read by `HomeWatch`. Off by default | Built and shipped (JAR-728) |
| `jarvis-websearch` (`plugins/websearch`) | bin `jarvis-websearch` | Web search plugin: searches `DuckDuckGo`'s HTML page with no API key, spaced and sent once per search; reads a page and cleans it to its article text, returns each page as an MCP `resource_link` for the answer's sources, and offers the search in the browser when `DuckDuckGo` refuses it | Built ([README](../../plugins/websearch/README.md), [research](../research/websearch.md)) |
| `jarvis-office` (`plugins/office`) | bin `jarvis-office` | Plugin `jarvis.office`: lists the open Word, PowerPoint and Excel documents; reads a Word document and replaces, inserts or formats its text (Track Changes forced on before every edit and the document's previous setting restored); reads a PowerPoint presentation and replaces text on a slide or appends text to one of its shapes; reads an Excel workbook's sheets and a range's cells, and sets a cell's number or text, as the call says (`xlsx.write`), or formula (`xlsx.write_formula`). Every edit keeps the formatting. An open document is named by its window name or its full path; a write asks on a card by default, and an Excel formula is asked each time. A `.docx` that is not open is read and edited by `docx.read_file` and `docx.edit_file` as OOXML, on every system and with no Office, each change a tracked change by `Jarvis`; their `path` is declared, so the gate canonicalizes it and applies the protected folders ([ADR-0065](../decisions/ADR-0065-office-files-by-path.md)). `xlsx.read_file`, `xlsx.write_file` and `xlsx.write_formula_file` do the same for a cell of an Excel file, every other part of it kept ([ADR-0119](../decisions/ADR-0119-excel-files-by-path.md)), and `pptx.read_file` and `pptx.edit_file` for a slide of a PowerPoint file ([ADR-0120](../decisions/ADR-0120-powerpoint-files-by-path.md)). Off by default; the COM tools answer « unavailable on this system » on Linux and macOS | Built for Word, PowerPoint, Excel and closed `.docx`, `.xlsx` and `.pptx` files; the HUD surface is not |
| `jarvis-writing` (`plugins/writing`) | bin `jarvis-writing` | Plugin `jarvis.writing`: reads the text selected in the application that has the focus and puts a rewritten version in its place. Windows reads the selection through UI Automation and falls back on the clipboard, which it saves and puts back afterwards, errors and panics included; Linux and macOS answer « unavailable on this system ». The selected text is untrusted output (ADR-0030), and a replacement asks on a card by default that shows the old and the new text; the plugin keeps the window it reads the selection in, gives it the focus back when the card takes it, and refuses the replacement when that window is gone or the selection changed meanwhile. Off by default | Built; the HUD surface, the shortcut that starts it, Word's Track Changes route and the Linux and macOS backends are not |
| `jarvis-mail` (`plugins/mail`) | bin `jarvis-mail` | Plugin `jarvis.mail`: lists and reads a mailbox over IMAP without changing it, and sends over SMTP, each mail asked on a card. Off by default | Built and shipped ([ADR-0162](../decisions/ADR-0162-mail-plugin-for-other-providers.md)) |
| `jarvis-mail-templates` (`plugins/mail-templates`) | bin `jarvis-mail-templates` | Plugin `jarvis.mail_templates`: keeps the user's mail templates (a name, a subject, a text with fields in braces) in its own file, lists, adds and removes them, and fills one, naming the fields still without a value; it sends nothing, the model sends the filled mail with the send tool of the user's mail connection. Off by default | Built and shipped ([ADR-0098](../decisions/ADR-0098-mail-templates-plugin.md)) |
| `jarvis-notes` (`plugins/notes`) | bin `jarvis-notes` | Plugin `jarvis.notes`: keeps the user's notes in its own file, lists and searches them, reads, changes and removes them. Off by default | Built and shipped, without a window ([ADR-0139](../decisions/ADR-0139-notes-plugin.md)) |
| `jarvis-music` (`plugins/music`) | bin `jarvis-music` | Plugin `jarvis.music`: plays, pauses and skips in the player already open, and says what is playing, through the media controls of Windows and MPRIS on Linux. On by default | Built and shipped, tried on Linux with test players only ([ADR-0158](../decisions/ADR-0158-music-through-the-systems-media-controls.md)) |
| `jarvis-study` (`plugins/study`) | bin `jarvis-study` | Plugin `jarvis.study`: `study.read_course` returns the text of a course PDF, Word `.docx` or PowerPoint `.pptx` file page by page, with the source page or slide of each part (PDF pages, Word page breaks, presentation slides); `study.write_sheet` lays out the revision sheet from the structure the model fills, as a PDF written with `lopdf` and the standard fonts (the default), a Word `.docx` through `jarvis-ooxml`, an HTML page or Markdown, and opens it ([ADR-0096](../decisions/ADR-0096-study-documents-laid-out-by-the-plugin.md)); `study.write_exercises` writes the exercises by level and their separate correction as two files of the same format, the correction beside the exercises as `<name>-corrige.<extension>`, or `<name>-answers.<extension>` in English (one declared path, which the gate canonicalizes and checks for both files); `study.quiz_start`, `study.quiz_answer` and `study.quiz_score` keep one quiz's questions, current question and score in memory — at most 16 quizzes of 10 questions — while the model asks one question per turn and judges the answer; the revision cards (`study.decks`, `study.cards_due`, `study.add_card`, `study.review_card`) are decks of questions and answers reviewed on five Leitner boxes, kept in `cards.json` in the plugin's folder and shown in its window. The reader is read-only and its text untrusted; the writers ask on a card and declare their `path`; the quiz asks nothing. Off by default | Built ([research](../research/plugins.md)) |
| `jarvis-reminders` (`plugins/reminders`) | bin `jarvis-reminders` | Plugin `jarvis.reminders`: creates, lists, changes, marks done, snoozes and cancels reminders with its `reminders.*` tools, one-off or repeating by day, weekday, chosen weekdays, a day of the month (the month's last day when shorter) or a year, the same local hour across a daylight-saving change; rings them as notices with « C'est fait » and « Plus tard » and a tag per reminder, clears the notice with `notifications/jarvis/notice_clear` when answered, and rings the missed ones together when its server starts. Its data is `reminders.json` under `<data folder>/plugin-data/jarvis.reminders/`, written on a temporary file, synced and renamed into place. On by default; its window lists them | Built (the engine side) |
| `jarvis-models` | lib and bin `jarvis-models` | The model manifest `models.lock` (address, size, SHA-256 of each file, the language of a voice) and, behind the default feature `download`, the checked, resumable download of the models into `<models>/<id>/` (under `<data>/models/` or the chosen folder, [ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)); the `jarvis-models` development tool fetches them for the benches and the CI, reading `models-folder.txt` when `--dest` is omitted; `ModelsFolder` implements the core's `ModelStore` for the models with an `app` part and records each checked file's SHA-256 beside it; `DiskModelsLocation` implements `ModelsRelocation` for verified moves and the previous folder's cleanup; the language catalogue (five offered models, one quantization each, plus retired profiles kept only when recorded as the active choice, each linked to a `language` and a `vision` entry) and the free-disk check before a download ([ADR-0071](../decisions/ADR-0071-language-model-installed-at-first-start.md), [ADR-0123](../decisions/ADR-0123-one-quantization-per-model.md)) | Built |
| `jarvis-voice` | lib | Audio capture, the wake on the name, VAD, speech recognition, synthesis, listening states | Silero VAD through sherpa-onnx, linked statically, built ([ADR-0025](../decisions/ADR-0025-sherpa-onnx-static-libraries.md)); microphone capture and sound levels built; the sentence queue of speech synthesis and its stop built; the `SttEngine` port and its sherpa-onnx `StreamingTransducer` built; the speech engine, its voices from `models.lock` and the voice threads' priority built; Nemotron loaded from the models folder with ADR-0034's settings on a raised thread, a reset at the start of an utterance, and a scripted engine for the chain's tests (feature `mock`) built; the `Endpointer`, which ends an utterance 800 ms after the speech detector's end of speech (a shorter pause does not end it, the recognizer's own segments are joined), drops one without text after 2.4 s, sends one longer than 20 s as it is, flushes the recognizer and gives `voice.final` with the text, the language of the settings, which the recognizer transcribes in (`SttEngine::set_language`, [ADR-0090](../decisions/ADR-0090-recognition-in-the-settings-language.md)) and the instants speech started and ended, built; short words said alone recovered, built: while Jarvis speaks or waits for an answer, or listens for his name at rest (`Endpointer::recover_short_words`, `ShortWord`), speech that ends with no text and whose loud part lasts 0.1 to 1.5 s is transcribed again on its own in the user's language (`ShortTake`, `SttEngine::start_short`: the word and 100 ms around it, said twice then three times in a fresh stream), decoded one chunk per block of the stream (`SttEngine::step_short`) so the listening thread never waits for it, and goes on feeding the recognizer, silence included, until the take is over (`Endpointer::recovering`); speech heard meanwhile (a cough, the word said again) does not drop it, a request the stream hears meanwhile wins over it, and speech said again after a take that gave nothing is tried in turn; a short take the stream gives no text for is transcribed on its own and its text goes as `voice.final` in the block that ends it, as heard, without list or rewrite, which the lone-answer rule and the core read like a phrase; a lone `ShortAnswer` (`oui`, `non`, `stop` and their exact English words) is echo while Jarvis speaks and the user's once he has finished, « stop » alone always the user's; at rest a take one of whose copies says the name gives `voice.final` « Jarvis », which wakes him; echo cancellation built (`sonora`'s AEC3); the loudspeaker and the voice link `VoiceServiceClient` built; the `Clock` port the output ring, the listening loop and the levels read time through, the system's in the application and a stepped one in a test ([ADR-0068](../decisions/ADR-0068-stepped-clock.md)), built. The wake at rest, Jarvis's name in Nemotron's transcript, built ([ADR-0080](../decisions/ADR-0080-wake-by-transcript.md)) |
| `jarvis-cli` | bin `jarvis` | Command-line client (`jarvis status`, `jarvis ask …`, `jarvis pause`, `jarvis stop`) over the core's local pipe: `\\.\pipe\jarvis` on Windows, `<data folder>/jarvis.sock` on Linux and macOS, each moved by `JARVIS_PIPE` | Built: the client and its transport; serving the pipe in the shell is planned |
| `jarvis-bench` | lib and bin `jarvis-bench` | Voice benches, a development tool outside the application: replays 16 kHz WAV files into an engine at microphone pace or faster, and measures word error rate, delays of the partial and final text, real-time factor, CPU and memory, at rest or under `stress-ng --cpu N`; speaks answers through the sentence queue and measures the first sound, the gaps between sentences and the real-time factor of a voice; mixes Jarvis's voice through a simulated room under a person's voice and measures the echo canceller (`echo`); speaks the voice test's sentence with each voice of `models.lock` into one WAV per voice, the samples the release ships (`samples`); replays a person's recording sessions (`labels.jsonl`) into the listening chain Jarvis runs, `jarvis_voice::OfflineListening`, at rest and in a conversation, with each recognition model, and counts wakes on the name, on traps and on the room, and word errors, never what was said (`recordings`); Markdown and JSON reports. A small Piper-synthesized corpus for CI in `corpus/ci`, French and English answers in `corpus/tts`; `corpus/compact.py` builds a one-voice corpus from two-track meeting recordings | Built with a fake engine. Speech synthesis built with Pocket TTS through Kyutai's vendored model code with its predefined voices (`--engine kyutai-pocket`). Speech recognition built: sherpa-onnx streaming transducers through `jarvis-voice`. Echo cancellation built. Recording sessions built. Its `Clock` port built ([ADR-0068](../decisions/ADR-0068-stepped-clock.md)): the system's in the binary, a stepped one in its logic tests (the fake voice, the playback and the speech measure, [ADR-0194](../decisions/ADR-0194-stepped-clock-sees-queues.md)), its real-time tests marked as the `real-time` nextest group |
| `jarvis-shell` | Tauri app | The application binary and the HUD frontend (`crates/jarvis-shell/`, Rust side in `src-tauri/`); the composition root that assembles Jarvis | Built: assembles Jarvis, the voice chain included, and opens the HUD |

Code that is neither on crates.io nor acceptable as a git dependency is vendored in `vendor/`, outside the workspace, as path dependencies ([ADR-0042](../decisions/ADR-0042-pocket-tts-voices.md)): `vendor/xn-ptts/` (the `ptts` crate of the xn-ptts fork) and `vendor/pocket-tts/` (Kyutai's Pocket TTS model code), each pinned to an upstream commit with its licenses.
`vendor/pulp/`, `vendor/xn-gemm/` and `vendor/tokenizers/` are crates.io crates at their locked versions, updated from `paste` (unmaintained) to `pastey` and patched in under their own names (`[patch.crates-io]`).
`vendor/rolling-file/` is patched in the same way, on `jiff` in place of `chrono`, and `vendor/dua-trash/` (the recycle bin) on `jiff` 1 in place of 0.2.
`vendor/README.md` lists the origin of each and every change. `jarvis-voice`, `jarvis-bench`, `jarvis-storage` and `jarvis-files` use them.

The spec also lists `jarvis-update` (updates and model sync) as a separate crate.
It does not exist, by choice ([ADR-0066](../decisions/ADR-0066-update-manager.md)): the model sync is `ModelInstaller` ([ADR-0047](../decisions/ADR-0047-models-installed-by-the-application.md)), and the update is the `Updater` port in `jarvis-protocol`, the `UpdateManager` service in `jarvis-core` and the adapter around `tauri-plugin-updater` in `jarvis-shell`.

### Dependencies between crates

Read from `cargo metadata` and checked by `node .github/scripts/check-crate-graph.mjs`: a dependency between two workspace crates that is not in the table fails the check, and so does a row whose dependency is gone.
Normal and build dependencies; development ones are in the script's second list. A crate that is not on the left depends on no other workspace crate. All five edges originally marked to confirm in [ADR-0074](../decisions/ADR-0074-checks-the-refactor-did-by-hand.md) are settled (2026-12-20): `jarvis-models` no longer depends on `jarvis-storage`, `jarvis-voice` reads voice models through the `VoiceModels` port in `jarvis-protocol` (with `jarvis-models` as a dev-dependency for tests only), `jarvis-model` shares `jarvis-process` as OS child-process infrastructure, and `jarvis-bench` is a development composition root.

| Crate | Depends on (workspace crates) |
|---|---|
| `jarvis-protocol` | `jarvis-protocol-derive` only, its compile-time derive: the contract stays a leaf at run time |
| `jarvis-protocol-derive` | none |
| `jarvis-core` | `jarvis-protocol` only |
| `jarvis-storage` | `jarvis-protocol` |
| `jarvis-process` | `jarvis-protocol` |
| `jarvis-model` | `jarvis-protocol`, `jarvis-process` |
| `jarvis-plugins` | `jarvis-protocol`, `jarvis-process` |
| `jarvis-models` | `jarvis-protocol` |
| `jarvis-voice` | `jarvis-protocol` |
| `jarvis-cli` | `jarvis-protocol` |
| `jarvis-bench` | `jarvis-models`, `jarvis-protocol`, `jarvis-voice` |
| `jarvis-ooxml` | none |
| `jarvis-plugin-kit` | none |
| `jarvis-desktop` | none |
| `jarvis-spoken` | none |
| the plugins (`echo`, `office`, `reminders`, `study`, `weather`, `websearch`, `notes`, `system`, `google`, `outlook`) | `jarvis-protocol`; `office` and `study` also `jarvis-ooxml`, `files`, `mail-templates`, `notes`, `reminders`, `study`, `google` and `outlook` also `jarvis-plugin-kit`, `system` and `screen` also `jarvis-desktop`, `files` and `system` also `jarvis-spoken`; every plugin with tools also `jarvis-protocol-derive`, its tools' names |
| `jarvis-shell` | `jarvis-core`, `jarvis-model`, `jarvis-models`, `jarvis-plugins`, `jarvis-protocol`, `jarvis-spoken`, `jarvis-storage`, `jarvis-voice`: the composition root, the only crate that sees them all |

The plugins speak MCP through `rmcp`; the shared crates they use are in the table above, and their tests use `jarvis-plugins` and `jarvis-protocol` as development dependencies.

### Ports and adapters

Each need of the core is a trait of `jarvis-protocol`; an adapter crate implements it and `Jarvis::assemble` (in the shell) wires them (AGENTS.md, « Ports and adapters »). Found by searching the implementations of each public trait of the protocol outside the mocks and the tests:

| Port (`jarvis-protocol`) | Adapter |
|---|---|
| `ChatModel`, `AnswerStream`, `ModelServer` | `jarvis-model` |
| `McpLauncher`, `McpSession`, `McpConnector` | `jarvis-plugins` |
| `ServerRegistry` | `jarvis-plugins` (`McpRegistry`), [ADR-0140](../decisions/ADR-0140-mcp-server-search.md) |
| `SessionStore`, `SettingsStore`, `ProfileStore`, `PluginStore`, `PermissionStore`, `MemoryStore`, `ConnectionStore`, `ConnectionVault` | `jarvis-storage` |
| `ModelStore`, `VoiceModels`, `ModelsRelocation` | `jarvis-models` |
| `VoiceLink` | `jarvis-voice` |
| `CpuProbe`, `GpuProbe`, `Updater`, `UpdateNotes`, `ModelsLocation` | `jarvis-shell` (the shell implements them itself, at the edge) |
| `Engine`, `ServerHost` | `jarvis-core`: `AgentLoop` is the engine the orchestrator drives, and takes the connections' servers in |

Two of these are also implemented inside `jarvis-core`, which is not an adapter and needs no outside crate for them: `SelectedModels` implements `ModelStore` over the adapter's store to expose only the selected models (`selected_models.rs`), and `AgentLoop` is the `Engine`.
The other implementations found in the core are test doubles.

### Modules of each crate

The top-level modules of each library (or binary) root, from its `mod` declarations, without the `#[cfg(test)]` ones (the count is the number of names listed). A module's role is in the `//!` header of its file.

**`jarvis-protocol`** (43 modules; `src/lib.rs`): `autostart`, `chat`, `command`, `connection`, `context_size`, `cpu`, `display`, `event`, `feed`, `folder`, `gpu`, `history`, `i18n`, `ids`, `mcp`, `memory`, `model`, `model_file`, `model_install`, `models_folder`, `notice`, `onboarding`, `permission`, `pipe`, `plugin`, `process`, `said`, `screen_reading`, `settings`, `shortcut`, `spoken_name`, `spoken_words`, `stop_words`, `theme`, `tool`, `traits`, `turn`, `units`, `update`, `verdict`, `voice`, `voice_models`, `mock`.

**`jarvis-core`** (25 modules; `src/lib.rs`): `agent`, `clock`, `connections`, `direct_command`, `events`, `listen`, `memory`, `memory_tool`, `model_install`, `models_folder`, `models_move`, `onboarding`, `orchestrator`, `permissions`, `plugins`, `plugins_tool`, `profiles`, `selected_models`, `sentence`, `sessions`, `settings_tool`, `status`, `telemetry`, `ui_show`, `update`.

**`jarvis-voice`** (18 modules; `src/lib.rs`): `aec`, `answer`, `capture`, `clock`, `echo`, `history`, `kernels`, `levels`, `priority`, `resample`, `service`, `silero`, `speech`, `stt`, `tts`, `vad`, `wake`, `words`.

**`jarvis-storage`** (14 modules; `src/lib.rs`): `config`, `config_store`, `confined`, `database`, `error`, `history_store`, `logs`, `memory_store`, `paths`, `permissions`, `plugins`, `secrets`, `skills`, `toml_file`.

**`jarvis-model`** (7 modules; `src/lib.rs`): `chat`, `devices`, `health`, `launch`, `manager`, `process`, `server_log`.

**`jarvis-process`** (6 modules; `src/lib.rs`): `linux`, `unix`, `windows`, `output`, `program`, `system` (the `System` trait of `system/contract.rs`, a leaf each system's adapter implements in `system/{linux,macos,windows}.rs`, selected as `Current`; any other system stops the build in `system/unsupported.rs`).

**`jarvis-plugins`** (9 modules; `src/lib.rs`): `connection`, `convert`, `describe`, `notices`, `object_lookup`, `offered`, `prepared`, `session`, `texts`.

**`jarvis-ooxml`** (7 modules; `src/lib.rs`): `docx`, `error`, `fixture`, `package`, `pptx`, `relationships`, `xml`.

**`jarvis-desktop`** (10 modules; `src/lib.rs`): `apps`, `area`, `battery`, `behind`, `contract`, `error`, `scalar`, `volume`, `window`, and the system's own (`windows`, `linux` or `macos`).

**`jarvis-models`** (13 modules; `src/lib.rs`): `catalogue`, `digest`, `download`, `error`, `install`, `installed`, `manifest`, `record`, `relocate`, `space`, `store`, `unpack`, `voice`.

**`jarvis-cli`** (3 modules; `src/lib.rs`): `client`, `commands`, `transport`.

**`jarvis-bench`** (13 modules; `src/lib.rs`): `corpus`, `echo`, `engines`, `fake`, `load`, `machine`, `metrics`, `recordings`, `replay`, `report`, `samples`, `tts`, `wav`.

**`jarvis-shell`** (20 modules; `src-tauri/src/lib.rs`): `assembly`, `autostart`, `bridge`, `builtin_plugins`, `clock`, `cpu`, `feed`, `folders`, `gpu`, `hud_windows`, `i18n`, `plugin_windows`, `presence`, `restart`, `routing`, `shortcuts`, `start_failure`, `system_paths`, `tray`, `updates`.

The plugins have one binary each with the modules named in their `main.rs`; the per-system code of a crate is under a `windows`, `linux`, `macos` or `unix` module (ADR-0014).
