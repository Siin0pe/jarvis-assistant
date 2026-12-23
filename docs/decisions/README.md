# Architecture decision records

One file per decision that the team has settled. An ADR is not edited once accepted: a later change gets a new ADR that supersedes it.
Open questions and leads that still need a prototype stay in [research/](../research/).

| ADR | Decision | Status |
|---|---|---|
| [0001](ADR-0001-windows-only.md) | Windows only for now | Superseded by 0014; OS-specific convention carried over |
| [0002](ADR-0002-llama-server-separate-process.md) | llama-server as a separate process | Accepted |
| [0003](ADR-0003-custom-agent-loop.md) | Custom agent loop in Rust | Accepted |
| [0004](ADR-0004-built-in-plugins-as-mcp-servers.md) | Built-in plugins as MCP servers (`rmcp`) | Accepted |
| [0005](ADR-0005-hud-svelte-vite.md) | HUD in Svelte 5 + Vite | Accepted |
| [0006](ADR-0006-typescript-bindings-ts-rs.md) | TypeScript bindings generated with ts-rs | Accepted |
| [0007](ADR-0007-permission-gate-and-tool-inputs.md) | PermissionGate rules and tool input handling | Accepted, confirmation settings superseded by 0010, then 0084 |
| [0008](ADR-0008-dependency-version-policy.md) | Dependency version policy | Accepted, Tauri version alignment superseded by 0011 |
| [0009](ADR-0009-trunk-based-development.md) | Trunk-based development | Accepted |
| [0010](ADR-0010-announce-steps-and-validation-levels.md) | Announce tool steps and choose a validation level | Accepted, validation levels superseded by 0084 |
| [0011](ADR-0011-tauri-version-alignment.md) | Tauri crate, CLI, API and plugin version alignment | Accepted |
| [0012](ADR-0012-local-storage.md) | Local storage: `%LOCALAPPDATA%`, SQLite history, TOML configuration, Credential Manager | Accepted, Linux and macOS folder and secrets in 0014 |
| [0013](ADR-0013-model-server-supervision.md) | Model server supervision: `jarvis-model`, API key per launch, restart rules, job object | Accepted, `unsafe` job object code superseded by 0017; Linux and macOS kill guarantee in 0020; output logged in part by 0088 |
| [0014](ADR-0014-windows-linux-macos.md) | Jarvis runs on Windows, Linux and macOS; CI multi-OS and dev bundles | Accepted, llama-server process state of the port superseded by 0020; macOS out of CI by 0069 |
| [0015](ADR-0015-agent-loop-ports-and-guards.md) | Agent loop: chat contract in `jarvis-protocol`, ports for tools and gate, guard rules | Accepted, unreadable skills rule extended by 0018 |
| [0016](ADR-0016-orchestrator-and-event-bus.md) | Orchestrator and event bus: one turn at a time, lossless bus, voice without Markdown | Accepted, `std` mutex superseded by 0018 |
| [0017](ADR-0017-reuse-libraries-for-sse-and-processes.md) | `sse-stream` for the chat stream, `process-wrap` for llama-server's process and job object | Accepted |
| [0018](ADR-0018-profile-manager.md) | Profile manager: `ProfileStore` port, switch in the background, fallback with a spoken notice | Accepted |
| [0019](ADR-0019-renovate-dependency-updates.md) | Automatic dependency updates with Renovate: Cargo, npm and GitHub Actions, Tauri grouped | Accepted |
| [0020](ADR-0020-llama-server-kill-on-linux-and-macos.md) | llama-server killed with its process group on Linux and macOS, and with Jarvis on Linux (`PR_SET_PDEATHSIG`); macOS degraded | Accepted |
| [0021](ADR-0021-quieter-renovate.md) | A weekly, grouped Renovate: Monday mornings, minor and patch in one pull request, 3 days' release age, rebase on conflict only, MSRV holds | Accepted |
| [0022](ADR-0022-composition-root.md) | The shell assembles Jarvis: required services named at start, optional ones (voice, plugins, gate, secrets) off with honest stand-ins, llama-server beside the executable | Accepted, `voice_output` off superseded by 0026, `NoVoice` superseded by 0038 |
| [0023](ADR-0023-core-without-system-access.md) | The core reads no file, clock or system name: skills given as `SkillDoc`s, a `Clock` port, the system named by the shell | Accepted |
| [0024](ADR-0024-permission-gate.md) | The permission gate: canonical paths and protected folders, rules, plan and card, « always allow » on one precise value | Accepted |
| [0025](ADR-0025-sherpa-onnx-static-libraries.md) | sherpa-onnx linked statically in `jarvis-voice`; CI builds with `SHERPA_ONNX_LIB_DIR` from an archive checked by SHA-256, in its own cache | Accepted |
| [0026](ADR-0026-voice-output-kept-in-config.md) | The voice output is kept in `config.toml` (`SettingsStore`, one `ConfigStore`), applied before it is recorded, one key edited at a time with `toml_edit` | Accepted |
| [0027](ADR-0027-bounded-event-bus.md) | The event bus is one `tokio::sync::broadcast` of 1,024 events: memory bounded, a subscriber that falls behind gets `Lagged(n)` and reloads the state | Accepted |
| [0028](ADR-0028-protected-folders-asked.md) | Protected folders asked every time and for that access only; the data folder and the user's forbidden folders refused; Linux and macOS lists; « always allow » keeps a mail's recipient, never a system command | Accepted, « always allow » superseded by 0084 |
| [0029](ADR-0029-bounded-engine-queues.md) | The agent loop's events bounded at 32 with backpressure raced with the cancel; plugin notices bounded; voice events unbounded as a stated exception | Accepted |
| [0030](ADR-0030-untrusted-sources-on-the-card.md) | The card names the tools whose results, text from outside, the model read earlier in the turn (`untrustedOutput`, `untrustedSources`) | Accepted |
| [0031](ADR-0031-wait-announcement.md) | A slow turn is announced by its relay: `turn.working` at 1.5 s without text or at a tool call, one spoken notice at 6 s, never over an answer | Accepted |
| [0032](ADR-0032-speech-synthesis-voices.md) | Speech synthesis without a GPL phonemizer: Coqui VITS CSS10 for French, English open, `min_sentence_chars` 0 | Superseded by [0042](ADR-0042-pocket-tts-voices.md) |
| [0033](ADR-0033-silero-vad-v6.md) | Silero VAD v6.3 detects speech in place of the spec's v5, at threshold 0.5, 250 ms shortest speech, 500 ms of silence, 1.2 s kept before a start; TEN VAD refused for its license | Accepted |
| [0034](ADR-0034-voice-models.md) | The S2 voice models: Nemotron 3.5 ASR Streaming 1.12 s for recognition, the voice threads above other programs; English voice open | Accepted, the language of recognition superseded by 0090 |
| [0035](ADR-0035-speech-engine-voices-and-priority.md) | The speech engine: voices declared in `models.lock`, one per language with no fallback across languages, changed without a restart, warmed up; voice threads raised per system (Linux nice −10) | Accepted |
| [0036](ADR-0036-echo-cancellation-aec3.md) | Echo cancellation with WebRTC's AEC3 through `sonora`, fed by an `EchoTap` on the speaker's output, run only while Jarvis speaks and 1.1 s after; `echoCancellation` turns it off | Proposed |
| [0037](ADR-0037-wake-word-feature-models-rebuilt.md) | The wake word's melspectrogram and embedding models are rebuilt from Google's Apache-2.0 `speech_embedding` weights, torch and torchaudio (BSD), equal to openWakeWord v0.5.1's | Superseded by [0080](ADR-0080-wake-by-transcript.md) |
| [0038](ADR-0038-voice-service-client.md) | The voice service `VoiceServiceClient` behind `VoiceLink`, opened through `VoiceParts` beside the model; one `voice.health` at start, typing works without the voice; a cpal loudspeaker; `VoiceLink::end_turn` | Proposed |
| [0039](ADR-0039-session-manager.md) | Sessions behind a `SessionStore` port: one turn recorded per write, in order and off the turn's way; a pause keeps the conversation, a stop closes it; the engine reads the past turns as `Arc<Turn>`; no summary at the close | Accepted |
| [0040](ADR-0040-ort-release-candidate-for-the-wake-word.md) | `ort` `=2.0.0-rc.15` runs the openWakeWord models, an exception to ADR-0008 for `ort` and `ort-sys` only | Superseded by [0080](ADR-0080-wake-by-transcript.md) |
| [0041](ADR-0041-checks-never-bypassed.md) | The whole local CI runs before every push (`pre-push` hook, `npm run ci`); no check is bypassed or weakened without the maintainers' agreement; `#[expect]` instead of `#[allow]`, and every exception list fails on an entry that no longer applies | Accepted |
| [0042](ADR-0042-pocket-tts-voices.md) | Kyutai's Pocket TTS speaks French (`french`, estelle) and English (`english`, azelma), through Kyutai's model code vendored in `vendor/` (not sherpa-onnx); int8 only with AVX2 | Accepted |
| [0043](ADR-0043-listening-thread-recognizer-and-barge-in.md) | The listening thread runs the recognizer, the echo canceller and the echo filter; barge-in comes from the text the `EchoFilter` judges the user's, not from speech detected alone | Proposed |
| [0044](ADR-0044-hud-windows-per-system.md) | The HUD's two windows, `main` and the reduced `orb`, switched by the HUD itself; what each window option does on Windows, Linux and macOS | Proposed |
| [0045](ADR-0045-hud-event-feed.md) | The HUD receives the core's events over a Tauri channel it opens, one message in flight until it acknowledges, with a snapshot of the core first and after every lag | Proposed |
| [0046](ADR-0046-plugin-servers-client.md) | The plugins' MCP servers are reached through a protocol port, implemented with rmcp in `jarvis-plugins`; child processes that die with Jarvis move to `jarvis-process` | Proposed |
| [0047](ADR-0047-models-installed-by-the-application.md) | The application installs the models of `models.lock` that have an `app` part, one at a time, reported as `models.state` with pause and resume (`models.download`, `models.pause`); a record of each checked file spares a start from hashing them again | Proposed |
| [0048](ADR-0048-tray-icon-per-system.md) | Jarvis's icon in the notification area is built by the shell from Rust; its menu sends `hud.show` and `listen.pause` / `listen.wake`, « Quitter » ends the application; Linux's AppIndicator reports no click and shows no tooltip, and Windows lets only the user keep the icon in view | Proposed |
| [0049](ADR-0049-hud-window-lifecycle.md) | Closing the main window hides Jarvis to the notification area, and ends it only without an icon there; minimizing is the system's; a window is seen while its page says so and the shell finds it on screen | Proposed |
| [0050](ADR-0050-start-with-the-computer.md) | Jarvis starts with the computer only on the user's yes, for that user only (`auto-launch` directly), read from the system each time; the entry passes `--hidden`, which opens no window while the notification area can bring it back | Proposed, point 5 (no window) superseded by 0113 |
| [0051](ADR-0051-orb-menu.md) | The orb's right-click menu is an HTML menu in the reduced window, not a native `Menu::popup`: the tray's actions as protocol commands, « Quitter » through Tauri's core `app.exit` with `core:app:allow-exit`, and the page's own keyboard (roles `menu`/`menuitem`, arrows, Enter, Escape, focus back on the orb) | Proposed |
| [0052](ADR-0052-settings-changed-by-the-model.md) | The model changes Jarvis's settings, never the permissions | Proposed, listening settings and stop shortcut superseded by 0055, validation mode by 0084 |
| [0053](ADR-0053-undescribed-tools-refused.md) | A plugin tool no manifest describes never runs: refused with no question, in every mode and whatever a rule says | Proposed |
| [0054](ADR-0054-parents-of-guarded-folders.md) | For a tool that is not read-only and shallow, a folder that holds the data folder or a forbidden one is refused, and one that holds a protected folder is asked | Proposed |
| [0055](ADR-0055-listening-settings-asked.md) | Listening delays, echo cancellation and the stop shortcut are asked on a card when the model changes them; the model's delays are capped | Accepted |
| [0056](ADR-0056-rules-allow-or-deny.md) | A permission rule allows or denies: an `ask` rule, which changed nothing, is refused | Superseded by 0084 |
| [0057](ADR-0057-preferences-remembered-by-a-tool.md) | The model keeps a preference with a tool, asked after text from outside | Proposed, validation mode superseded by 0084 |
| [0058](ADR-0058-deny-rules-and-values-not-strings.md) | A `deny` rule on an argument fails closed: a list is read element by element, and a value it cannot read refuses the call; an `allow` rule matches a string only | Proposed |
| [0059](ADR-0059-stop-keys-and-readable-setting-card.md) | The model never takes the stop shortcut's keys, even while they are off; the settings card reads in words, with units, in the turn's language | Accepted |
| [0060](ADR-0060-where-the-builds-plugins-are-read.md) | The build's plugins: folders in the application's resources, servers' programs beside the executable, the user's choice in `config.toml` | Proposed |
| [0061](ADR-0061-plugins-restarted-by-voice.md) | A plugin given up is turned on again by voice: « oui, relance-le » or `plugins.enable`, never asked twice in a row | Proposed, validation mode superseded by 0084 |
| [0062](ADR-0062-turn-hooks-refused.md) | A manifest that names a turn hook is refused until something calls it | Proposed |
| [0063](ADR-0063-files-plugin.md) | What `jarvis.files` may do: no recursion in a read-only tool, nothing overwritten but by a write, off by default | Proposed |
| [0064](ADR-0064-tool-labels.md) | A tool has a label in each language, optional in the manifest; the HUD picks the settings' language | Proposed |
| [0067](ADR-0067-plugin-popups.md) | Plugin popups: a closed list of typed surfaces, a closed privacy note, buttons that are tools | Proposed |
| [0065](ADR-0065-office-files-by-path.md) | A `.docx` that is not open is reached by its own tools, on a `path` the gate canonicalizes and checks; the COM tools never open a file | Proposed |
| [0066](ADR-0066-update-manager.md) | Updates from GitHub Releases through an `Updater` port, a core `UpdateManager` and a Tauri adapter; no `jarvis-update` crate; never installed during a turn | Proposed |
| [0068](ADR-0068-stepped-clock.md) | A `Clock` port for the voice and its benches, stepped by the test; real-time tests kept apart | Accepted |
| [0069](ADR-0069-macos-out-of-ci.md) | macOS no longer built nor tested in CI, no macOS release; Jarvis stays multi-OS by design, Windows the reference, Linux checked | Accepted |
| [0070](ADR-0070-llama-server-cuda-sidecar.md) | The release ships the CUDA build of llama-server (llama.cpp b13098, CUDA 13.5, native Blackwell code) and NVIDIA's runtime files as a Tauri sidecar and resources, added by the release's `--config`; a missing or old driver is said in the `down` reason | Proposed |
| [0071](ADR-0071-language-model-installed-at-first-start.md) | The language model is installed at first start: one profile per card size naming `models.lock` ids, only the selected one downloaded, the server started when it is ready, the free disk checked | Proposed |
| [0072](ADR-0072-onboarding-journey.md) | The first-launch journey: seven steps the core orders, one `onboarding` key in `config.toml`, `onboarding.get/go/finish/restart` and `onboarding.state`, the choices through the existing commands, the language model downloaded after step 3 | Accepted |
| [0074](ADR-0074-checks-the-refactor-did-by-hand.md) | What the refactor checked by hand and which of it becomes a check: the crate graph is built (`check-crate-graph.mjs`), the rest is already automated or proposed, with the tool read for each | Accepted |
| [0075](ADR-0075-agent-files-by-zone.md) | The rules agents read are split by zone: a root `AGENTS.md` under 200 lines, one per crate with a one-line `CLAUDE.md`, theme files in `docs/rules/`, `docs/architecture.md` as an index, and a check that no rule is lost or written twice | Accepted |
| [0076](ADR-0076-business-types-lints-and-typestate.md) | Business types: the lints tried on the workspace with their alert counts, the HUD rule, and the typestate candidates judged one by one (Proposed) |
| [0077](ADR-0077-plugins-shipped-and-installation-guarded.md) | The installers ship the built-in plugins of a list in the repository, built and staged by the release and checked in the built installer, the Windows installer emptying `plugins/` first; the installation folder is refused like the data folder | Proposed |
| [0078](ADR-0078-model-download-disk-side-and-smoothed-time-left.md) | A model download hashes and writes on a thread of its own fed by a bounded queue, keeps one connection per file and one model at a time (measured), and its time left follows the last seconds (indicatif's 15 s weighting) | Proposed |
| [0079](ADR-0079-announcement-written-to-be-heard.md) | The plan's announcement is written to be heard: a file by its name, a setting in words, a question when a card waits; keys as the HUD writes them | Accepted |
| [0080](ADR-0080-wake-by-transcript.md) | Jarvis wakes on his name in Nemotron's transcript at rest, read by the call rule; no wake word model, `ort` or ONNX Runtime library of its own; the wake has no sensitivity setting; Nemotron runs with `blank_penalty` 2.0 on 2 threads | Accepted, greedy search and half-heard spellings superseded by [0094](ADR-0094-name-boosted-and-heard.md) |
| [0081](ADR-0081-listening-paused-by-the-model.md) | The model pauses listening when asked in any words (`listen.pause`), never closes the conversation; the follow-up window left to decide | Superseded by 0083 |
| [0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) | A tool's summary and a plugin's notice in English and French; the card and the announcement in the turn's language, a notice in the settings'; no identifier in a summary | Proposed |
| [0083](ADR-0083-rest-and-pause-on-request.md) | Jarvis goes back to rest without a word when a window ends or nothing is exchanged; 5 min without an exchange close the conversation; only a request of the user pauses listening (« pause », the HUD's `listen.pause`) | Accepted; point 4 replaced by 0096 |
| [0084](ADR-0084-tool-permission-set-by-the-user.md) | Each tool has a permission the user sets in the plugin page: a rule with no argument, `allow`, `ask` or `deny`, any of the three on any tool, sending a mail and inviting included; without one, « Demander » for a tool with a reason to confirm, else « Toujours »; no global validation mode; « always » on a card sets the tool | Proposed, the « Autorisations » page superseded by 0109 |
| [0085](ADR-0085-mail-plugin.md) | `jarvis.mail` reads IMAP over implicit TLS, never deletes or flags a mail, moves with IMAP `MOVE` only, refuses a trash or spam destination, and records each sort to move it back; a sort asks on a card (`move_mail`); it writes from templates and sends over SMTP, each mail asked on a card in every mode, never « always » (`send_mail`) | Superseded by the MCP connections (planned) |
| [0086](ADR-0086-agenda-plugin.md) | The agenda plugin reads `.ics` files and a CalDAV calendar with `ical-rs` and its own CalDAV client over `reqwest`; invitations are sent by the CalDAV server after a card each time; Outlook through COM is not read | Superseded by the MCP connections (planned) |
| [0087](ADR-0087-s1-language-models-measured.md) | S1 measured the 4, 8 and 12 GB models over every tool (96 to 98 %), and confirms them; a 16 GB card gets Qwen4-35B-A3B in ISTA-DASLab's GSQ-RCO IQ3_XXS, proposed, beside the 27B, kept | Proposed |
| [0088](ADR-0088-language-model-whole-on-the-gpu.md) | The language model whole on the GPU: vision projector on the processor, one slot, llama-server's placement and speeds in the log | Proposed |
| [0089](ADR-0089-plugin-windows.md) | A plugin's window is its manifest's page, served by the shell with its own CSP and loaded in a sandboxed frame of the history's and the settings' frame; it runs only its own tools (`tool.run`, one call reviewed by the gate without the model) and hears only its own calls | Proposed |
| [0090](ADR-0090-recognition-in-the-settings-language.md) | Speech recognition transcribes in the language of the settings, never a guessed one; every `voice.final` carries it | Proposed |
| [0091](ADR-0091-voice-samples.md) | Each voice's sample is the voice test's sentence spoken by Jarvis's own voice engine when the release is built (`jarvis-bench samples`), shipped in the HUD as Ogg Opus with its voices' licenses, and played by « Écouter un essai » while the voice is not downloaded | Proposed |
| [0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md) | A path is read as a model writes it (a usual folder's name, `~`, quotes, a wrong case) by the gate's resolver before it is checked; a missing path names the closest ones; tools and prompt carry examples of calls; `jarvis.system` is a closed list of typed commands, never a shell | Proposed |
| [0093](ADR-0093-function-window-contract.md) | A function window calls its plugin's tools and gets one result per call (`call`, `result`, `cancel`); a read the gate would neither announce nor ask runs unseen, outside any turn (`tool.run` answers `tool_answered`), a change is a turn; the HUD sends `changed` when the plugin's data may have changed, by voice included | Proposed |
| [0094](ADR-0094-name-boosted-and-heard.md) | Nemotron searches a beam with « Jarvis » as hotwords written in its own pieces; the call rule hears the name with another first sound (« Travis ») where a call stands, before a comma or a request | Proposed |
| [0095](ADR-0095-plugins-that-need-others.md) | A plugin names the plugins it needs (`[plugin] requires`): turning it on turns them on, turning one off turns it off after « Fonctions » asks, a plugin needed and absent or a cycle is refused, the installer ships them together, and the plugin's tool descriptions and skill give the model the order | Proposed |
| [0096](ADR-0096-study-documents-laid-out-by-the-plugin.md) | The study plugin lays out its revision sheets and exercises itself from a structure the model fills, as HTML, Word, Markdown or a PDF written with `lopdf` and the standard fonts (no browser, no embedded font), PDF by default, and opens the file written | Proposed |
| [0097](ADR-0097-follow-up-hears-every-reply.md) | In the window an answer opened, every transcript with a word is a request but a flow of speech past 200 characters; the bound of 3 requests without « Jarvis » guards from a television, and the cue of a reply (short, said to Jarvis, taking up the exchange, none) is logged, never acted on | Proposed |
| [0098](ADR-0098-mail-templates-plugin.md) | `jarvis.mail_templates` keeps the user's mail templates and fills them, naming the fields still without a value; it sends nothing, and the model sends the filled mail with the send tool of the user's mail connection, reviewed on its own card | Proposed |
| [0099](ADR-0099-plugins-off-offered-by-the-model.md) | The system prompt names the plugins that are off, one line each; the model offers one with `plugins.enable` instead of saying it cannot, and a plugin the user left off turns on only on the user's « oui » on a card, whatever the tool's permission | Proposed |
| [0100](ADR-0100-recognition-model-choice-and-second-pass.md) | The recognition model is a setting: light (Nemotron's stream alone), medium or heavy (Nemotron's stream, then Canary 180M Flash or Parakeet TDT 0.6B v3 transcribes each ended request again); the chosen model downloads on demand and applies without a restart | Proposed |
| [0101](ADR-0101-model-pauses-and-stops-itself.md) | The model pauses (`listen.pause`) or stops (`turn.stop`) itself when the user asks it in their own words, each ending the turn as the direct command does; « tu es là ? » said alone is answered without the model | Proposed |
| [0102](ADR-0102-connections.md) | A connection is an MCP server online over Streamable HTTP, signed in to in the browser with the MCP authorization, its tokens in the system credential store, its tools beside the plugins' under the same gate, their output untrusted | Proposed |
| [0103](ADR-0103-connections-in-functions.md) | « Fonctions » lists the connections beside the plugins, tagged « Connexion »; a window adds one from its address, read before it is recorded, and follows its sign-in; a connection's tool asks by default (`online_service`), its default published with its state | Proposed |
| [0104](ADR-0104-connection-catalogue.md) | The catalogue (`connection.catalogue`) offers Google Agenda, then Gmail, on Google's endpoints without elicitation (`/mcp/v1self`), each saying what it reads and changes, signed in to with Jarvis's Google client ([0121](ADR-0121-google-client-of-jarvis.md)); Outlook follows with Softeria's server once a connection can start a local server | Proposed |
| [0105](ADR-0105-connection-proposed-by-the-model.md) | The model proposes a connection with `connections.add { url }`, an MCP server online only; the user adds it with a click on a card asked whatever the tool's permission, with no « toujours », then it connects | Proposed |
| [0106](ADR-0106-spoken-yes-to-a-step-heard.md) | After text from outside, a « oui » said aloud answers a card whose steps stay on the computer, said in one sentence, once Jarvis said that sentence aloud (`spokenYes`), an announcement past 200 characters said by the names of its steps; a step that sends something out is answered on screen, and « non » is always taken | Accepted |
| [0107](ADR-0107-tool-that-changes-nothing.md) | A manifest tool may say `changesNothing`: « Fonctions » shows it as « Lit seulement », the gate never reads it; refused beside `readOnly` or `confirm`; `files.search` says it and stays announced | Proposed |
| [0108](ADR-0108-slow-tool-says-its-wait.md) | A `readOnly` tool declares `slow = { en, fr }` in its manifest: the core says that sentence as the call starts, in the spoken wait announcement's place, never the model, once per turn and never over an answer | Accepted |
| [0109](ADR-0109-permissions-shown-where-they-act.md) | No settings page « Autorisations »: a rule on one value shows under its tool in « Fonctions », with « Retirer »; the forbidden, protected and data folders show in « Confidentialité »; same `permission.settings` and `permission.update` | Proposed |
| [0110](ADR-0110-files-window-journal-and-open.md) | `jarvis.files` keeps a journal of its last 50 changes (paths and kind, never a content, on this computer), read by `files.recent`; its window lists it, and a page may ask the HUD to open « Confidentialité » on the user's click (`open`) | Proposed |
| [0111](ADR-0111-connection-tools-loaded-on-demand.md) | A request never passes the context: the tools take half the budget, the largest owners waiting for `tools.load`, a request still too long is told to the user and never sent; past a tenth of the context the connections' tools are named in `tools.load`'s index and loaded on demand for the turn; a tool set to « Jamais » is never offered; « Fonctions » warns past 40 tools | Proposed |
| [0112](ADR-0112-ids-come-from-a-tool.md) | An identifier the model passes comes from a tool result of the turn: a manifest's `ids` names those arguments, and the agent loop runs no call whose value no result held, telling the model to list first; a deletion of data that is not a file asks first (`delete_data`), for `reminders.cancel` and `mail_templates.remove` |
| [0113](ADR-0113-orb-at-computer-start.md) | Started with the computer, Jarvis opens as the orb, created shown without the focus; `--hidden` keeps its name; no window while the first-launch journey is open | Proposed |
| [0114](ADR-0114-recognition-model-recommended-by-the-processor.md) | A first launch preselects the medium recognition model on a processor that runs AVX2, the light one otherwise; the journey's microphone step and « Écoute et mémoire » say which one is recommended | Proposed |
| [0115](ADR-0115-long-term-memory.md) | Long-term memory: a closed conversation's requests kept by the core's `Memory` through the `MemoryStore` port, recalled by words with SQLite FTS5 into the system prompt, a `memory` setting, `memory.list` by page *(renumbered from duplicate 0049)* | Proposed |
| [0116](ADR-0116-tool-access-and-parsed-rules.md) | A tool's manifest says one `access` (`reads`, `readsShallow`, `changesNothing`, `changes`) instead of three flags; the gate keeps each tool parsed as `ToolRules`, where a confirmation exists only for a change and a wait sentence only for a read | Accepted |
| [0117](ADR-0117-muse-glimmer-and-gpu-vision-with-ram-offload.md) | Muse Glimmer 1.5 (30B) beside Qwen4-35B-A3B (`32gb-glimmer`), llama.cpp b13551, vision (`--mmproj-offload`) and compute on the GPU, automatic RAM weight offloading (`--moe-cache-fit`, `--fit on`) and hybrid GPU + RAM selection in onboarding | Proposed |
| [0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md) | Turn speech pacing: silence on short tool turns, one opening phrase (« Je m'en occupe. » or a slow tool's sentence) on long tasks spoken via `VoiceLink::speak_while` and dropped if stale before playback, only confirmation cards spoken aloud | Accepted |
| [0119](ADR-0119-excel-files-by-path.md) | An Excel file is changed one cell at a time by `jarvis-ooxml`, and read by `calamine`, with no Office and on every system | Proposed |
| [0120](ADR-0120-powerpoint-files-by-path.md) | A PowerPoint file is read and changed one slide at a time by `jarvis-ooxml`, with no Office and on every system | Proposed |
| [0121](ADR-0121-google-client-of-jarvis.md) | A Google account is linked in one click: Jarvis has one Google client, compiled into the official builds from the repository's secrets and never in the public code | Proposed |
| [0122](ADR-0122-mail-sent-after-a-card.md) | A mail is sent after one card that shows all of it, asked each time; that « oui » answers Google's approval form for this call only | Proposed |
| [0127](ADR-0127-stop-silences-then-pauses.md) | The voice stops first when the user interrupts; « Arrêter » silences Jarvis, then pauses listening and keeps the conversation | Proposed |

## Template

```md
# ADR-NNNN: Title

- Status: Proposed | Accepted | Superseded by ADR-NNNN
- Date: YYYY-MM-DD
- Tickets: JAR-N

## Context
Why a decision is needed.

## Decision
What we do.

## Consequences
What it makes easier or harder.

## Sources
Primary sources only.
```
