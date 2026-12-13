# Core: protocol, turn, agent loop, start, permissions, notices, settings

`jarvis-core` and the protocol it speaks.

## Internal protocol (spec §6.7)

Status: **built** in `jarvis-protocol` (JAR-2).
Protocol version 38 (JAR-338 made a tool's `summary` and a plugin's notice `Localized`, English and French; JAR-334 replaced the English reason of a failed model download with a `ModelFailure` kind, in `ModelItemStatus::Failed`, `ModelInstall.error` and `ModelStoreError`; JAR-265 added `profile.add` and the `not_a_gguf` error, `ModelProfile.modelPath` and `customModel`, the `CatalogueModel` list of `OnboardingState` with `ModelStrength`, and `OnboardingState.profileChosen`; JAR-262 added `OnboardingState.machine` with `MachineState` and `NvidiaCard`, `GpuProbe::card` and `MINIMUM_DRIVER_MAJOR`; JAR-261 added `onboarding.get`, `.go`, `.finish`, `.restart`, the `onboarding` outcome, the `onboarding_refused` error, the `onboarding.state` event, `CoreStatus.onboarding` and the `SettingsStore::save_onboarding` port; JAR-254 added `updateChannel` to `CoreSettings`, and the `Updater` port takes the channel to check; JAR-213 added `shallow` to a tool's policy; JAR-159 added `CoreStatus.version` and the size of a ready update; JAR-169 added `[[front.popups]]`, `popup.shown`, `popup.closed` and `popup.close`; JAR-36 added the `unavailable` phase of `update.state`; JAR-238 added the tools' labels; JAR-4 moved `ModelProfile` and `PermissionRule` to `camelCase`; JAR-64 made `turn.submit` carry only text; JAR-69 made `history.list` page with a cursor; JAR-105 split the listening delays of `CoreSettings` and added `voiceOutput`; JAR-109 added the shortcuts' keys, `shortcut.list` / `set` and `shortcuts.state`; JAR-115 added `turn.working`; JAR-9 added the `history_unavailable` error; JAR-103 added `echoCancellation` to `CoreSettings`; JAR-138 added the `unavailable` error and made `CoreStatus.voice` and `update` optional until their service reports; JAR-149 made `theme.select`, `theme.changed` and `CoreStatus.theme` carry a `Theme`: a plugin's colors or none, and `dark` or `light`; JAR-137 added the HUD's `Feed` and `CoreStatus.speaking`; JAR-142 added `turn.first_word`; JAR-147 gave each planned call the `value`, `folder` and `always` the approval card shows, and the card its `always` offer; JAR-145 added `showTelemetry` to `CoreSettings`; JAR-154 added the manifest's `description` and `hosts`, which the settings show; JAR-157 added `history.resume` and `history.delete`, and the `SessionStore::delete_session` port; JAR-37 added `models.download`, `models.pause`, `models.state` and `CoreStatus.models`; JAR-183 added `listen.woke` and `WakeSource`; JAR-186 added `hud.show`, which the core publishes as `ui.show`; JAR-10 made `memory.list` page with a cursor and a total, and added the `memory` setting and the `memory_unavailable` error; JAR-171 added `voice.list`, `voice.test`, the `voices` outcome and the `voice_unavailable` error; JAR-195 added `cpuPercent` and `lastFirstTokenMs` to `telemetry.tick`; JAR-189 added `autostart.get`, `autostart.set`, the `autostart` outcome, the `autostart_failed` error and the `SettingsStore::save_autostart_asked` port; JAR-192 added the `sensitive_setting` permission reason; JAR-172 replaced `ToolResult.isError` with `outcome`, the recorded turns rewritten by a migration; JAR-170 added the `resource_link` content of a tool result; JAR-233 added `CoreStatus.settings` and `CoreStatus.shortcuts`, so a HUD that starts reads the recorded settings and the registered shortcuts instead of its own defaults; JAR-26 added the `edit_document` permission reason after `invite`, so `docx.edit` asks in the default `sensitive` level too).

Types are defined once in Rust (serde) and generated in TypeScript for the HUD in `crates/jarvis-shell/src/lib/protocol/` by `cargo test` ([ADR-0006](../decisions/ADR-0006-typescript-bindings-ts-rs.md)).
On the wire: messages are tagged with `type` (the names below), other enums are `snake_case` strings, fields are `camelCase` everywhere, in `config.toml`, `permissions.toml` and the plugin manifest too (checked when `jarvis-protocol` builds); identifiers are strings.
Plugin manifests (`jarvis-plugin.toml`) are parsed and validated by `PluginManifest::from_toml` (plugin API line `1`).
A manifest accepts only the shortcut keys the shell can register, an `alwaysAllowBy` that is a JSON pointer, plugin, server and widget names that are not blank, and hosts that are not IP addresses (JAR-248).
A tool may declare `label = { en, fr }`, its short name for the activity: the gate copies it into the call and the HUD shows it in the settings' language, English by default ([ADR-0064](../decisions/ADR-0064-tool-labels.md), JAR-238).
`[plugin]` carries a `description` (required, not blank) and `hosts`, the DNS names its network access reaches (lowercase, RFC 1123, only with the `network` permission), both shown in the settings (JAR-154).
Design and gaps with the spec: the JAR-2 design document in Linear.
The named pipe carries one `PipeFrame` per line (`hello`, `request {id, command}`, `reply {id, outcome}`, `event`); both sides first send `hello` and the core refuses another version.
The endpoint is `\\.\pipe\jarvis` on Windows and `<data folder>/jarvis.sock` on Linux and macOS, each moved by `JARVIS_PIPE` (JAR-11); the CLI's client is built, the shell's server is not built yet.
`turn.submit { text }` carries only typed text: the core builds the other `UserInput` sources itself (voice from `voice.final`, action from `tool.run`, notice from a plugin or Jarvis), so the HUD or the CLI cannot pass a request off as a plugin's or as Jarvis's own words.
Commands, `UserInput` and `PipeFrame` refuse unknown fields ([ADR-0007](../decisions/ADR-0007-permission-gate-and-tool-inputs.md) §6).
Any change to a serialized type bumps `PROTOCOL_VERSION`; the HUD ignores event types it does not know.
Scripted event streams for working on the HUD without the core are written by `cargo test` to `crates/jarvis-shell/src/lib/protocol/fixtures/`.

| Channel | Transport | Content |
|---|---|---|
| Voice ↔ core | tokio channels | `voice.*` events, `tts.*` commands |
| HUD ↔ core | Tauri IPC | Events; commands `status`, `turn.submit`, `turn.interrupt`, `tool.run`, `permission.decide`, `speech.stop`, `permission.settings` / `update`, `profile.list` / `select`, `plugin.list` / `enable` / `disable` / `settings` / `configure`, `theme.select`, `hud.show`, `notice.dismiss`, `settings.get` / `update`, `audio.devices`, `voice.list` / `test`, `update.check` / `install`, `hud.visibility`, `listen.wake` / `pause` / `stop`, `voice.set_mode` / `ptt` / `output`, `history.list` / `get` / `resume` / `delete`, `memory.list` / `forget` / `clear`, `shortcut.list` / `set` |
| Core → llama-server | HTTP on 127.0.0.1 | OpenAI-compatible chat (`/v1/chat/completions`, streamed), health (`/health`) |
| Core ↔ plugins | MCP over stdio | Plugin tools, called by the agent loop |
| HUD ↔ plugin widgets | `postMessage` | Events allowed by the plugin manifest |
| CLI → core | Local pipe: Windows named pipe, Unix domain socket | Same commands as the HUD |

Events published by the core: `turn.started`, `turn.delta`, `turn.working`, `tool.plan`, `tool.call`, `tool.progress`, `tool.result`, `permission.request`, `permission.decision`, `turn.ended`, `turn.first_word`, `speech.state`, `listen.state`, `listen.woke`, `telemetry.tick`, `plugin.state`, `model.health`, `profile.changed`, `voice.output`, `theme.changed`, `notice`, `notice.closed`, `settings.changed`, `update.state`, `onboarding.state`, `voice.health`, `voice.level`, `ui.show`, `shortcuts.state`, `models.state`, `popup.shown`, `popup.closed`.
Voice events: `voice.wake`, `voice.speech_start`, `voice.final` (text, language, end of speech), `voice.bargein`, `tts.started`, `tts.ended`, `voice.health`; sound levels through a latest-value channel (`levels()`).
Voice commands: `tts.speak(text, turn_id, lang)`, `tts.stop()`, `voice.set_mode(listen | muted | ptt)`, plus `configure(settings)`, `input_devices()`, `report_levels(on)`.
Every event carries the `turn_id` and a monotonic timestamp, so logs from all components can be joined.

Main domain types (spec §7): `Session`, `Turn`, `ToolCall`, `TurnStatus` (running, waiting for permission, done, interrupted, failed), `ListenState` (idle, active, paused), `Decision` (allow, deny, ask), `ValidationMode` (off, sensitive, actions, all), `ToolPlan`, `MemoryItem`, `ModelProfile`, `PluginManifest`.

## A turn

Status: **built** in `jarvis-core` (`Orchestrator`, `EventBus`, JAR-47; [ADR-0016](../decisions/ADR-0016-orchestrator-and-event-bus.md); the bus bounded to 1,024 events, [ADR-0027](../decisions/ADR-0027-bounded-event-bus.md)), with the voice's events (`voice.final`, stop, barge-in, `tts.*`) and the turn, speech and profile commands wired, the sessions recorded by the `SessionManager` (JAR-9, [ADR-0039](../decisions/ADR-0039-session-manager.md)) and the permission gate built (JAR-8, [ADR-0024](../decisions/ADR-0024-permission-gate.md)).
The real loop is interrupted within 200 ms in `tests/orchestrator.rs`.

1. A final utterance (`voice.final`) or typed input creates a `Turn`; `turn.started` is published.
2. Plugins subscribed to `turn.before` may add context (read-only). **Planned**: until then a manifest that names a turn hook is refused ([ADR-0062](../decisions/ADR-0062-turn-hooks-refused.md)).
3. The engine streams `text_delta`, `tool_use`, `tool_refused`, `tool_progress`, `tool_result` and `done`. A call the gate refused is streamed as `tool_refused` (JAR-216): the turn keeps it, so the history and a snapshot show « refusé », and it is never published as `tool.call`.
4. The tool calls of one model response go to the PermissionGate together, as a plan.
   When a call changes something or needs validation, Jarvis first says what it is about to do: `tool.plan` carries "Je vais …", shown and spoken when the voice is on (JAR-205, built: the turn's relay says the plan's own announcement, under the turn's id, as soon as the gate publishes it, so before the step runs and before a card waits; nothing when the voice is off or the plan has no announcement, and a lagging relay misses the plan rather than saying a stale one).
   The relay follows the bus for the whole turn, so every plan of it is said once, however late the step comes; the spoken wait announcement stays off after a plan, so the two are never doubled.
   The announcement is written to be heard, apart from the card (built, [ADR-0079](../decisions/ADR-0079-announcement-written-to-be-heard.md)): a path by its last name, a setting by its name and new value in words, « , d'accord ? » at the end when a card waits.
   The announcement goes through a Markdown filter of its own, not the one that tracks the answer's: a code block the answer opened and never closed cannot mute it (JAR-223).
   Then either nothing needs validation and the calls run, or, when the user's validation mode asks for it, `permission.request` asks "Je continue ?" and the turn waits.
   The user answers by voice or by text: "oui" / "non" said or typed, the card's buttons, or the CLI; they may refuse some calls of the plan.
5. Text deltas go to the HUD and to the sentence splitter, which sends one sentence at a time to `tts.speak`.
   A turn that takes time is announced (JAR-115, built, [ADR-0031](../decisions/ADR-0031-wait-announcement.md)): with no text for 1.5 s, or as soon as a tool is called or a plan announced, `turn.working` puts the orb in « je m'en occupe » without a word, until the next `turn.delta`;
   with still no answer 6 s after the start, a spoken notice says it once. Never over an answer under way, after a plan (« Je vais … »), or once `speech.stop` silenced the turn; the timers end with the turn, interrupted or not.
6. Barge-in, "stop", `turn.interrupt` or a new request: the model request, the running tools and the speech stop, the turn ends as interrupted within 200 ms (spec §6.2) with its partial answer kept, open cards close, and a new request starts the next turn in the same session.
   `speech.stop` only silences the current answer.
7. `turn.ended` carries the latency measures; the turn is recorded (JAR-9, built).

Context budget (JAR-201, built, `agent/prompt.rs` and `agent/prompt/budget.rs`): before each request to the model, the agent loop brings its messages and the tools' definitions within `ctxSize × 24,000 / 32,768` estimated tokens (spec §6.3; 24,000 for the standard profile);
an image counts 2,048 tokens (proposed: a 1920×1080 capture), not its base64 text. The system prompt and the current request are always sent.
Of the images the current turn's tools returned, the newest are kept, as many as half the budget holds and one at least (proposed); an older one is replaced by a note.
A tool result is cut to half the budget at most (proposed), so one result never pushes the whole conversation out; then the newest history turns are kept and the oldest dropped whole; then the longest results are shortened.
A result cut ends with a note saying so. The arguments of the current turn's calls are never cut, nor are the system prompt and the request: made of them alone, a request can still pass the budget, and the model server then refuses it.
The estimate is one token per 3 bytes of UTF-8, the system prompt's budget test's (JAR-116), so no tokenizer is loaded; the history's summary stays deferred ([ADR-0039](../decisions/ADR-0039-session-manager.md) point 8).

Sessions (JAR-9, built, [ADR-0039](../decisions/ADR-0039-session-manager.md)): the orchestrator keeps the open session, its turns shared with the engine as `Arc<Turn>` (`TurnContext::history`, the turns before the current one, never copied).
The `SessionManager` records each turn when it ends, and again when its first word is heard after its end, through the `SessionStore` port, which `jarvis-storage`'s `HistoryStore` implements over `jarvis.db`: one turn per write (`INSERT … ON CONFLICT DO UPDATE`), never the whole session;
the writes run on the blocking pool, in order, one waiting per turn at most, so a slow database never delays a turn, its interruption or the voice, and a failed write is logged and stays at the head of the queue, tried again at the next record, so no later turn overtakes it;
the history's reads wait for the writes asked before them, so a session closed a moment ago is read whole. A pause (`listen.pause`, EF-26) and the return to rest keep the session: the next request continues it.
`listen.stop` closes it (EF-27): the running turn is interrupted and recorded, and a new session opens for the next request; 5 minutes without an exchange close it the same way (JAR-350, see « Listening timers »); the end of Jarvis closes it too and waits for the last writes.
`history.list` (page size 1 to 100, refused when the command is read) and `history.get` (the open session with its running turn, or a recorded one) read the history; a database that cannot be read answers `history_unavailable`.
`history.resume` (JAR-157) reads the recorded session first, so an unknown one (`unknown_session`) or a failed read leaves the conversation in progress untouched;
then it interrupts the running turn, closes the open session as `listen.stop` does, and opens the recorded one, its turns moved behind `Arc`s, never copied, so the next turn reads them as history and is recorded after them.
`history.delete` (JAR-157) closes the open session first when it is the one deleted, drops that session's writes still waiting, waits for the write under way, then deletes the session, its turns going with it (`ON DELETE CASCADE`) and its memory items losing their source (`ON DELETE SET NULL`, found by the index `memory_by_source` of a new migration);
a write of it that fails meanwhile is not kept for a retry, which would record it again. Export is off until its format is set (JAR-157).
No summary is made at the close: the spec's summary is the history's beyond the context budget (§6.2, §6.3), not built yet, and the memory keeps the requests of a session closed by `listen.stop` or `history.resume`, never of one deleted (JAR-10, below).

Memory (JAR-10, built, [ADR-0049](../decisions/ADR-0049-long-term-memory.md)): the core's `Memory` (`jarvis-core/src/memory.rs`) keeps its items through the `MemoryStore` port, which `jarvis-storage`'s `MemoryBank` implements over `jarvis.db` on its own connection.
When a conversation closes (`listen.stop`, « au revoir », the end of Jarvis), the orchestrator hands the closed session to the memory, which keeps, in a task it owns and once the history has written the turns, each request typed or said whose turn ended `done` and that is not a direct command, at most 400 bytes (`MEMORY_ITEM_MAX_BYTES`, proposed), once, dated by its turn's end: a request kept before takes the new date.
The close never waits for the disk; a failed write is kept for the next close; the memory's commands and the end of Jarvis wait for the keeps started before them.
A lasting preference the user states is kept during the turn (JAR-177): the core tool `memory.remember` carries one text of at most 300 characters (`PREFERENCE_MAX_CHARS`, proposed) and 400 bytes, kept with `MemoryKind::Preference` through the same store and port;
a preference the call cannot read is refused, and one in a step that follows text from outside asks a card (ADR-0030) with no « toujours », so a lasting rule never keeps what that text may have chosen ([ADR-0057](../decisions/ADR-0057-preferences-remembered-by-a-tool.md), proposed).
A notice says what was remembered, and that « Écoute et mémoire » can forget it.
Each turn, the agent loop recalls at most 4 items (`RECALL_K`, proposed) sharing words with the request, ranked by SQLite FTS5's BM25 without case or accents, and lists them in the system prompt as context;
a memory that cannot be read gives none and the turn goes on. The setting `memory` (« Retenir tes demandes », on by default) turns keeping and recall off;
`memory.list` (newest first, by page with a cursor and the total count, each item with its kind), `memory.forget` and `memory.clear` work either way, and a database that fails answers `memory_unavailable`.

Direct commands (JAR-113, built): `DirectCommand::recognize` reads a final utterance that is nothing but a command, in French or English, whatever its case, punctuation, apostrophes and a « Jarvis » before or after it: interrupt (« stop », « tais-toi », « attends »), close the follow-up window (« merci », « c'est bon », « thanks »), pause (« pause », « arrête de m'écouter », « stop listening to me », « arrête de me répondre »), end the session (« arrête d'écouter », « au revoir », « goodbye »), repeat, shorter, yes / no, and (JAR-191, phrases proposed) a new conversation (« nouvelle conversation », « on recommence », « new conversation », « start over »), the voice cut (« réponds par écrit », « coupe ta voix », « tais-toi pour de bon », « text only », « mute your voice ») and restored (« reparle », « remets ta voix », « speak again », « voice on »), and (JAR-176) a plugin turned on again (« oui, relance-le », « relance-le », « restart it », said or typed, only while a plugin's notice asks and is still open; else the words go to the model).
Anything longer goes to the model (« stop, en fait cherche-moi… »). Apart from « plus court » and from « oui » or « non » with no turn running, they run without asking the model.

Running them (JAR-114, built, `orchestrator/direct.rs`): « répète » says the last answer again in its own language, without the model, under a speech id of its own, which it ends (`VoiceLink::end_turn`), so the voice reports its `tts.ended` and the listening timers see the end of an answer (JAR-276);
with the voice off, it shows the answer again as a notice. While a turn runs, it leaves it running and says so.
« plus court » starts a turn whose request stays the user's words, with an instruction to shorten the last answer added to that turn's system prompt (`extra_context`).
« oui » and « non » answer the card the running turn waits on through the `Cards` port, which the `PermissionGate` implements (`allow_once` for every call the card shows, none rejected, or `deny`);
a « oui » to a card that names untrusted sources (ADR-0030) is taken on screen only, as the voice never read them. With no turn running, « oui » and « non » go to the model as an answer;
with a turn running and no card open, they are ignored, as a new turn would cut the approved calls.
A pause, a goodbye, « répète » or « plus court » before any answer, « répète » during a turn and a « oui » taken on screen only are confirmed by a ready-made phrase in the language the user spoke, as a notice flagged to be said aloud when the answers are.

The commands that change something that lasts (JAR-191, built): « nouvelle conversation » closes the session as `listen.stop` does (the running turn is interrupted, the session stays in the history and gives its requests to the memory), listening goes on, and a follow-up window opens, so the next request needs no « Jarvis ».
« oublie ça », proposed by the ticket, is not recognized: whether it also keeps the session out of the memory is not set yet.
« coupe ta voix » and « reparle » take the same path as `voice.output` (EF-14, [ADR-0026](../decisions/ADR-0026-voice-output-kept-in-config.md)), are confirmed once the voice follows, and record the choice in a task of their own, which the end of Jarvis waits for, so a slow disk never delays what is said next.
They stop no turn themselves, but one being spoken when the command is said was already cut by the barge-in (EF-05, [ADR-0043](../decisions/ADR-0043-listening-thread-recognizer-and-barge-in.md)). The confirmation of a cut is only shown;
the others are notices flagged as spoken, as the other commands' (nothing reads such a notice aloud yet). A follow-up window opens after them when no turn runs.
The HUD changes the same setting with the switch « Réponses à voix haute » of Réglages › Voix, which moves only when the core's value does.

Listening states (JAR-106, built; JAR-350, built, [ADR-0083](../decisions/ADR-0083-rest-and-pause-on-request.md)): the orchestrator's `ListenController` holds IDLE (rest), ACTIVE (awake) and PAUSED (spec §7) and is the only one to change them.
`wake(source)` (`voice.wake`, Jarvis called by his name in the transcript, [ADR-0080](../decisions/ADR-0080-wake-by-transcript.md); or the shortcut and `listen.wake`) wakes Jarvis in the conversation kept at rest, or a new one once the last was closed, and resumes the paused one; the listening timers take him back to rest without a word, the session kept (`Request::Rest`, which leaves a pause as it is);
`pause()` stops listening and keeps the session (EF-26) for as long as the pause lasts, and does nothing at rest. Only the user asks for it: the direct command (« pause », « arrête de m'écouter ») or the HUD's `listen.pause` (the orb's menu, the tray, the shortcut); the model has no listening tool. The HUD shows « En pause » apart from « Au repos » (the orb, its bubble, the central core);
`stop()` (« au revoir », « arrête d'écouter », `listen.stop`) stops listening, then the orchestrator closes the session (EF-27, [ADR-0039](../decisions/ADR-0039-session-manager.md)).
Each new state is published as `listen.state` and sent to the voice chain through `VoiceLink::set_listen_state`, in the order the requests changed it; a request that changes nothing publishes no state.
Every wake is also published as `listen.woke` (its source, the wake word or the shortcut), after the `listen.state` it caused if any: a « Jarvis » said in a conversation already listening opens a new window and changes no state, and the HUD still shows at once that it was heard, as a ring out of the orb's and the central core's heart (`src/lib/wake.ts`, JAR-183).
Out of ACTIVE, a transcript is another voice in the room and is dropped (EF-25): only a call by the name (`voice.wake`, the voice's call rule) and the shortcut count.
A pause does not interrupt the running turn, and a barge-in still cuts an answer being spoken in every state (EF-05).
The controller tells the voice first and records the state after, so a call dropped halfway records nothing and is sent again when repeated.

Listening timers (JAR-107, built; JAR-350, built), as decided on JAR-15 (2026-12-05): in ACTIVE, Jarvis hears a request without the wake word only inside a listening window, `idleTimeoutMs` (8 s, §6.1) after a wake (said again mid-conversation, it opens a new one) and `followUpMs` (20 s) after a turn's answer (`on_turn_ended`, so an answer only shown gets one too) and again after Jarvis's speech ends (`tts.ended`, `on_answer_spoken`).
When a window ends, Jarvis goes back to rest (`listen.state` IDLE, nothing said) and « Jarvis » is needed again; the session stays open. « merci », « c'est bon », « thanks » end it at once (`close_window`). A window that ends while a turn runs or Jarvis speaks leaves him awake until that end, which opens a window again.
After 3 requests in a row heard without the wake word (the one after a wake is said with it), the window closes as the third is heard and its answer takes Jarvis back to rest once the turn ends and its speech too (`FOLLOW_UPS_WITHOUT_WAKE`, JAR-240): a television that talks in each window started a turn in each and Jarvis answered it without end; now it gets 3 turns at most. Each wake starts the count again. This is a guard, not the answer of JAR-240: telling the user's voice from another (JAR-125) is still to measure and decide in an ADR.
An utterance whose speech started inside a window (`voice.speech_start`, `on_speech_start`), or that carried the wake word (its speech starts before « Jarvis » is recognized), is heard whenever its transcript comes (`hears_final`), so a request said just before the window closes is not lost: the window's end waits for it, unless the return to rest without an exchange came first;
the voice reports no speech end without text, so the start is what counts, and the next start replaces it.
Without an exchange for `autoPauseMs` (1 min, EF-28; 10 s at the shortest choice of the settings, JAR-236), counted from the wake, the end of the last turn or of Jarvis's last speech, a card answered by voice or an answer said again, Jarvis goes back to rest, the session kept: it ends a wait for a transcript that never came.
Without an exchange for 5 minutes (`ListenTimeouts::session_end`, `SESSION_END`, not a setting), counted from the same moments at rest as awake, the conversation ends as `listen.stop` ends it: listening stops, the controller tells the orchestrator (`session_ended`), whose voice task closes the session (history, then memory) unless a wake, an exchange or a turn came meanwhile (`take_session_due`); the next wake opens a new one. A pause clears it and keeps the conversation however long it lasts.
Neither timer runs while a turn runs (its tools may take minutes) or Jarvis speaks (`tts.started` to `tts.ended`).
Speech alone is no exchange and holds neither the rest nor a window: it may be any voice in the room, and a television kept a conversation awake for ever (JAR-236); a request heard holds the rest through its turn.
The lengths but the 5 minutes come from `CoreSettings` (`ListenTimeouts`, through `OrchestratorConfig`); `settings.update` changes them for the next timer armed, one already running keeps its end (JAR-149).
Each timer is a task on tokio's clock that holds the controller weakly and no lock while it waits; replacing or clearing a timer (a pause, a stop) cancels its task through a `DropGuard`;
a timer that fired just as it was replaced finds its token cancelled, read under `timers`, and does nothing.
Each expiry and every rearm an exchange causes (`on_turn_started`, `on_turn_ended`, `on_activity`, `on_tts_started`, `on_answer_spoken`, `close_window`) take the controller's `order` (JAR-224): an exchange and an expiry are applied one at a time, so a rearm can neither arm a follow-up window between the expiry's check and its `timers.clear` nor be lost to it.

## Agent loop

Status: **built** (JAR-44 chat client, JAR-45 sentence splitter, JAR-46 loop, JAR-47 orchestrator and event bus). Custom loop in Rust behind the `Engine` trait ([ADR-0003](../decisions/ADR-0003-custom-agent-loop.md)); its ports and guards: [ADR-0015](../decisions/ADR-0015-agent-loop-ports-and-guards.md).

`AgentLoop` (`jarvis-core`, module `agent`) runs a turn: system prompt and conversation (`agent/prompt.rs`), the model's answer streamed through `ChatModel`, its tool calls checked (`agent/calls.rs`), reviewed together by the `PlanGate` (JAR-8) and run in order by the `ToolExecutor` (JAR-7), skills read with `load_skill` from memory (`agent/skills.rs`: the application reads a plugin's `skills/` folder with `jarvis_storage::skills::read` and gives them as `SkillDoc`s when it enables the plugin, JAR-61, [ADR-0023](../decisions/ADR-0023-core-without-system-access.md)).
Both ports are traits in `agent/ports.rs`, implemented later by the core's tool registry and permission gate; the loop is tested with doubles and the protocol's `MockChatModel`.
A turn's events reach the orchestrator through a channel of 32 (`ENGINE_EVENTS_KEPT`): the loop waits while it is full, and a cancel still stops it within 200 ms ([ADR-0029](../decisions/ADR-0029-bounded-engine-queues.md)).
The loop keeps the tools whose results, text from outside, the model read in the turn, and each plan carries them (`untrustedSources`) so the card warns ([ADR-0030](../decisions/ADR-0030-untrusted-sources-on-the-card.md)).
An answer the model cut at its length limit (`FinishReason::Length`) keeps its text, is said incomplete in the turn's language through the answer's own stream, and runs none of its cut tool calls (JAR-204).

The chat client, `LlamaClient` in `jarvis-model`, sends `/v1/chat/completions` with `stream: true`, the API key as a bearer token, `stream_options.include_usage`, thinking on or off through `chat_template_kwargs.enable_thinking`, and, when tools are sent, `parallel_tool_calls` (the calls of one answer form one plan).
Images go as `image_url` data URIs.
It streams text and thinking, rebuilds tool calls from their pieces, and ends with the finish reason, the tool calls with their arguments as raw text (the loop parses them and retries a malformed call once), and the token counts and speed. An answer that says it acts (« je vais… », « c'est noté ») or that it cannot (« je ne peux pas… ») and calls no tool, before any tool ran in the turn and with the thinking mode off, is asked again once with a thinking of 32 tokens (`agent/claims.rs`, `Thinking::Budget`, JAR-317): the model knew the tool but wrote the intention as text.
Dropping the stream closes the request.

The `SentenceSplitter` in `jarvis-core` groups the answer's text deltas into sentences for `tts.speak` (EF-04): a sentence ends at `.`, `!`, `?` or `…` (or a run of them) with its closing quotes once whitespace follows, or at a line break so list items are spoken one by one;
numbers, addresses, French and English abbreviations, initials and list numbers do not end one. It releases a sentence as soon as the next character arrives, so it adds no other wait before the first word (ENF-01).

| Setting | Value (spec §6.2) |
|---|---|
| Max steps per turn | 12, then Jarvis says what it did and what is left |
| Tool timeout | 30 s |
| Malformed tool call | Error sent back to the model, one retry |
| Answer cut at the length limit | Its text stays, Jarvis says it is incomplete in the turn's language, and none of its tool calls runs (JAR-204) |
| Model "thinking" mode | Off by default (voice latency), can be enabled |
| System prompt | ≤ 2,000 tokens, the core's own text checked by a unit test (JAR-116), what plugins add not bounded yet; skills listed by name, loaded on demand with `load_skill`; asks for short spoken answers in the turn's language (`agent/prompt.rs`) |
| History | Summarized beyond 24,000 tokens |
| Interruption | Cancellation token stops the model request and running tools (MCP `notifications/cancelled`); `turn.ended` within 200 ms (spec §6.2) |
| Validation | Per plan (one model response); mode `off`, `sensitive` (default), `actions` or `all`; a protected folder asked in every mode, for that access only; the data folder, the installation folder (ADR-0077) and the user's forbidden folders refused; a change to a folder that holds one of them judged the same way |

HUD telemetry and sound levels (§6.7, EF-13, ENF-02, JAR-140, built): `jarvis_core::Telemetry` handles `hud.visibility`.
While the HUD is visible it publishes `telemetry.tick` at once and then every second (`TELEMETRY_TICK`, a tokio interval that skips a missed tick), and relays the voice's levels as `voice.level` after `report_levels(true)`;
hidden, both tasks are cancelled and joined, then `report_levels(false)`: nothing is measured or published for a hidden HUD.
The levels are read from the voice's `watch` channel, which keeps the latest value only, so a slow HUD skips levels and no queue grows.
Each value of a tick comes from where it is measured, and an unknown value is `None`, never zero: the speed (llama-server's `timings.predicted_per_second`: live while an answer is written, then the last timed answer's through the engine's `Done { usage }`), the first token of the last answer that wrote one and the last first word (`tts.started`, as `turn.ended` carries it), all kept by the orchestrator's `TurnMeasures`;
the context used, the prompt and answer tokens of the open session's last model request (0 for a session that sent nothing yet, reset by `listen.stop`), and its size, the active profile's `ctxSize`;
the graphics card, from the `GpuProbe` port (`jarvis_protocol::gpu`).
The shell plugs `gpu::system()` (`gpu.rs`), one adapter per system (JAR-166): NVIDIA's NVML through `nvml-wrapper` on Windows and Linux, loaded from the driver at run time (`gpu/nvml.rs`), so a machine without an NVIDIA card gets `None` rather than a failure.
The same probe reads the card once for the journey's machine step (JAR-262, `GpuProbe::card`): its name, its total and free memory and the system driver's version, through the library already loaded, so `None` on a machine without it;
the kernel's `/sys/class/drm/card*/device/` counters on Linux for AMD (`gpu/sysfs.rs`, bytes turned into MiB); on macOS no reading yet, every value `None` with one debug line (`gpu/macos.rs`).
NVML is initialized once and a failed load remembered, so a machine without it is neither retried nor logged every second; every blocking call (NVML's, the counter files') runs on the blocking pool.
A card of another vendor on Windows (DXGI's `QueryVideoMemoryInfo` and PDH's "GPU Engine" counters) and macOS's Metal reading are follow-ups: such a machine shows none, never a made-up zero (`gpu/windows.rs`, `gpu/macos.rs`).
The CPU load of the whole machine (JAR-195) comes from the `CpuProbe` port (`jarvis_protocol::cpu`), which the shell implements with `sysinfo` (`cpu.rs`): one `System` for the life of Jarvis, refreshed on the blocking pool.
A load covers the time since the previous reading, so the core drops the first one of each feed (`cpuPercent` is `None` on the first tick after the HUD is shown).
The speed is live: `jarvis-model` asks llama-server for its `timings` on every chunk (`timings_per_token`), gives `ChatEvent::Speed`, the loop relays it as `EngineEvent::Speed` and the orchestrator keeps it;
a speed of 0, which llama.cpp sends for the first token (`n_gen_tps`, `tools/server/server-common.h`), is no speed.
`/metrics`' `predicted_tokens_seconds` was not used: it is an average over a bucket that a scrape resets, not the answer's speed. `lastFirstTokenMs` is the turn's `firstTokenMs`, set as the first text comes.
CPU of Jarvis's and llama-server's processes alone is not read. `hud.visibility` reaches it through the bridge;
the HUD sends it with JAR-136, whose shell `HudPresence` combines the windows (visible while one is) and tells `Telemetry::set_visible` the combined value; a hidden or minimized window is not seen, whatever its page says (JAR-187).
`Jarvis::stop` hides it. The context used is counted per profile: after `profile.select` it is 0 until the new model answers. `crates/jarvis-core/tests/telemetry.rs` checks it on tokio's paused clock.

First word heard (ENF-01, JAR-112, built): measured on the injected `Clock` from the end of speech that `voice.final` carries (the turn's start for a typed request) to the turn's `tts.started`, the voice's first sound.
When the sound comes while the turn runs, `turn.ended` carries it in its `LatencyStats`; when it comes after the turn ended, the turn is recorded again with it.
Either way the core publishes it once, as soon as it is measured, in `turn.first_word` (JAR-142): the HUD's central core shows it without waiting for the turn's end, and an answer spoken after the end still reaches it.
`first_token_ms` and `total_ms` are timed on the monotonic clock from the turn's start, not on the injected one.
`crates/jarvis-core/tests/first_word.rs` checks it end to end, over the real `AgentLoop`, a scripted model and the mock voice, with each step taking its own time on a manual clock (the transcript, the model's thinking and the synthesis each take their own time), so a measure from any other origin gives another value.
`telemetry.tick`'s `lastFirstWordMs` is not filled yet (no telemetry tick is published).

## Start of Jarvis

Status: **built** in `jarvis-shell` (`Jarvis::assemble`, JAR-62, [ADR-0022](../decisions/ADR-0022-composition-root.md)).
The shell is the composition root: it reads the configuration and the storage, builds the model server, and plugs the adapters into the core's ports.
Its helpers sit in `assembly/config.rs` (the system time zone and the starting theme), `assembly/database.rs` (the conversation and memory stores) and `assembly/permissions.rs` (the permission gate).

1. The logs start, then Jarvis is assembled.
   A required service that is missing stops the start, with a message that names it (shown in a message box, JAR-68): the data folder, `config.toml`, `permissions.toml` when it exists (the spec's defaults before), `jarvis.db` (opened and migrated), the llama-server program, a model profile and its files in `<data>/models/`, and the system time zone.
2. The window opens at once. In the background, the orchestrator follows the model server's health, then the model starts on the active profile (`starting`, then `ready`); a typed request is refused (`model_unavailable`) until it is ready, and a spoken one starts no turn: Jarvis says the model is not ready yet (JAR-348).
3. The shell also gives the core what it would otherwise read from the system (JAR-61, [ADR-0023](../decisions/ADR-0023-core-without-system-access.md)): the wall clock (`SystemClock`, behind the core's `Clock` port), the system's name for the prompt (`OrchestratorConfig::os`) and its time zone.
   The core reads no file, no clock and no system name.
4. The global shortcuts are registered (JAR-108, built): Ctrl+Space sends `listen.wake` (EF-01), Ctrl+Shift+P `listen.pause` (EF-26), Ctrl+Shift+S `listen.stop` (EF-27), to the orchestrator's `ListenController` (JAR-106), which publishes the listening state and passes it to the voice, keeps the session on a pause and closes it on a stop (JAR-9).
   The shell decides nothing. `tauri-plugin-global-shortcut` registers them from Rust behind the shell's `GlobalKeys` trait, so the capabilities grant the HUD no permission and there is no npm package.
   A Wayland session gives no global shortcut to an application (`global-hotkey` speaks X11 only, and fails silently without it), so the shell does not register them there, nor without an X server (`DISPLAY`), and logs it;
   the commands reach the orchestrator in the order pressed, at most 1,024 waiting (a press past that is dropped and logged); a shortcut the system refuses is logged too, and never stops the start (ADR-0014).
   Their keys are settings (`CoreSettings::shortcuts`, JAR-109, built), Ctrl+Space, Ctrl+Shift+P and Ctrl+Shift+S by default;
   the shell's `ShortcutService` registers them, publishes `shortcuts.state` (each shortcut's keys and `active`, `invalid`, `refused` or `unavailable`) and shows a notice for keys refused or invalid;
   `shortcut.list` reads the same state for a HUD that opens later.
   `shortcut.set` registers the new keys before letting the old ones go, so keys that cannot be read, that would be taken from typed text (no Ctrl, Alt or Super key, or Ctrl+Alt on a character key, AltGr on Windows), that another shortcut of Jarvis has, or that the system refuses leave the old ones active;
   accepted keys are recorded in `config.toml` through the `SettingsStore` port, one key with `toml_edit`. The settings screen that sends it is JAR-20, over the IPC bridge of JAR-17.
5. The assembled `Jarvis` is the Tauri state.
   The HUD's commands go through one Tauri command, `command` (JAR-138, built; `bridge.rs`), which takes a `Command` and answers a `CommandOutcome`: it gives the command to `Jarvis::handle` (`status` and `notice.dismiss`, then `Orchestrator::try_handle`, the settings, the microphones and the theme included (JAR-149), then the `PermissionGate`'s `permission.decide` / `settings` / `update`, then the `Telemetry`'s `hud.visibility`, then the `ModelInstaller`'s `models.download` / `models.pause`, JAR-37), then to the `ShortcutService` (`shortcut.list` / `set`);
   a command no service handles yet (plugins JAR-7) is refused with `unavailable`, never answered with a pretended success. The app manifest of `build.rs` declares `command` and the main window's capability grants only `allow-command`.
   `status` and `notice.dismiss` are answered by the core's `StatusBoard`: the listening state, the conversation (none until its first turn), the running turn, the profile, the settings in use, the voice output and the model's health from the orchestrator, the open cards from the gate, and the states only events carry (`voice.health`, `theme.changed`, `update.state`, open notices, at most 1,024, and the shortcuts of `shortcuts.state`) from the `EventBus`, which keeps them as it publishes each event, under the lock that numbers it, so no reader can lag behind them;
   `notice.dismiss` closes a notice and publishes `notice.closed`. The voice and the update are `null` until their service reports (no update check exists before JAR-36);
   the voice mode is `listen`, the one the voice chain runs in between push-to-talk presses (JAR-168). In the HUD, `send(command)` (`src/lib/bridge/send.ts`) is the only call to `invoke` for a command.
   The core's events reach the HUD through its feed (JAR-137, built; [ADR-0045](../decisions/ADR-0045-hud-event-feed.md)): the HUD opens a Tauri channel with the command `subscribe`, and the shell's `Feeds` (`src-tauri/src/feed.rs`) runs one task per window, owned under its label, that sends a `Feed::Snapshot` (`status`, the open conversation, the bus's `seq` read just before) and then the bus's events in batches, one message in flight until the HUD calls `feed_ack`.
   A HUD that stops reading leaves its events in the bus's bounded buffer; on `Lagged(n)` the feed sends a new snapshot with the count lost, never a silent gap.
   The task stops when its window is destroyed, its page subscribes again, its channel is gone, or Jarvis exits. The app manifest declares `command`, `subscribe` and `feed_ack`;
   the main window's capability grants these three, the orb's `allow-command`, and each only the window permissions it uses (JAR-136).
   `hud.visibility` goes first through the shell's `HudPresence`, which records it under the sending window's label (JAR-136); the core's `Telemetry` hears whether any window is seen from the task that follows it (`presence::tell_core`).
   In the HUD, `TauriSource` (`src/lib/bridge/feed.ts`) feeds the store and the `CoreClock`, aligned on the core's `tsMs`; the main window's full screen draws the central core and its panels from that store, as the demo does (JAR-180, built);
   the bridge's diagnostic page (`Live.svelte`) is a dev tool, shown by `?bridge` in a dev build only.
   Its first journey (JAR-141, built; `Journey.svelte`) is the first real use of both: a request typed in a field goes as `turn.submit`, the answer shows as its `turn.delta` arrive, « Interrompre » sends `turn.interrupt`, a « Je continue ? » card opens on `permission.request` with buttons that send `permission.decide`, and a refusal shows as the core gave it (`model_unavailable`, with the model's state beside the field while it starts).
   A typed « oui » or « non » is sent as any request: while a turn runs, the core answers its open card with it instead of starting a turn (`Orchestrator::try_handle`), as `turn.submit` promises;
   one that answers nothing (no card open, or a « oui » to a card that names untrusted sources, ADR-0030) is refused with `invalid_argument` and its reason in the user's language, and the turn goes on, where a new turn would have cut it.
   `tests/journey.rs` runs the whole journey on the assembled Jarvis with a fake llama-server.
6. When Jarvis quits (« Quitter Jarvis » in its icon's menu, or the main window closed with no icon there, JAR-187), the model server stops, then the last log lines are written.

Every tool call goes through the permission gate (`PermissionGate`, JAR-8, see Permissions).
The voice is `VoiceServiceClient` (JAR-110, [ADR-0038](../decisions/ADR-0038-voice-service-client.md)), opened by `Jarvis::start` beside the model on `SystemVoice`'s parts; a part that fails is one `voice.health` and typing keeps working.
The build's plugins are loaded and hosted as « Plugins » says (JAR-175): `Jarvis::start` starts the enabled ones, `Jarvis::stop` stops them. The secrets are opened by the feature that needs them.

## Permissions

Status: **built** in `jarvis-core` (`PermissionGate`, JAR-8, [ADR-0024](../decisions/ADR-0024-permission-gate.md)), plugged in at start.
See [ADR-0007](../decisions/ADR-0007-permission-gate-and-tool-inputs.md) and [ADR-0010](../decisions/ADR-0010-announce-steps-and-validation-levels.md).
Paths are canonicalized by the shell (`PathResolver`, with `soft-canonicalize`: links followed, dangling ones included) before the protected folder check, and the tool gets the canonical value;
a card waits for `permission.decide` until the turn ends, and no answer runs nothing;
« always allow » adds one precise rule, the value taken character for character (outside Windows `\` included, JAR-209; on Windows `\` and `/` are one separator), to `permissions.toml`.
A rule that could never do anything (an empty tool or one padded with spaces, an `ask` effect ([ADR-0056](../decisions/ADR-0056-rules-allow-or-deny.md)), an argument that is not a JSON pointer, only one of argument and pattern, a blank pattern) or an invalid glob is refused when it is loaded, updated or added: the start fails and names it, and a save does not write over such a file (JAR-197).
Not detected: a tool name no manifest could give (`Files.Delete`), and a well-formed pattern that no real value takes (`~/…`, a relative path).
Built (JAR-215, [ADR-0058](../decisions/ADR-0058-deny-rules-and-values-not-strings.md)): a `deny` rule on an argument fails closed: a list is read element by element (a list of recipients), and a value the rule cannot read (a number, a boolean, `null`, an object, or a list holding one or another list) refuses the call;
an `allow` rule matches a string only.
Built (JAR-241): on the way to the argument it names, a `deny` rule follows a list by index or through each of its elements (`/attendees/email`), and refuses a call whose pointer it cannot follow (a value that is no object, a list in a list).
An argument the call leaves out, or a pointer that cannot be followed, matches no rule.
Built (JAR-122, [ADR-0028](../decisions/ADR-0028-protected-folders-asked.md)): a path in a protected folder is asked every time, in every mode and whatever a rule allows, for that access only;
lasting access is given by taking the folder off the list in the settings; Jarvis's data folder, its installation folder (its programs and the plugins' manifests, JAR-296, [ADR-0077](../decisions/ADR-0077-plugins-shipped-and-installation-guarded.md)) and the folders the user forbids (`forbiddenFolders`) are refused with no question; default lists for Windows, Linux and macOS.
Built (JAR-198, [ADR-0054](../decisions/ADR-0054-parents-of-guarded-folders.md)): for a tool that is not read-only, a path that holds the data folder or a forbidden folder is refused too, and one that holds a protected folder is asked every time, as deleting or moving it takes them along.

Two rules: a path in a protected folder, or a change to a folder that holds one, is asked every time (in or above Jarvis's data folder, refused); a file deletion, a system command, sending a mail or inviting others asks for confirmation. Everything else runs without confirmation.

Before a step that changes something, Jarvis says what it will do (« Je vais… »);
validation then follows the user's `ValidationMode` (`off`, `sensitive` by default, `actions`, `all`), see [ADR-0010](../decisions/ADR-0010-announce-steps-and-validation-levels.md). "Always allow" on a tool that asks for confirmation covers one precise value of one argument, never the whole tool (`PermissionRule::check`): the argument its manifest names (`alwaysAllowBy`, a mail's recipient), else its path;
never for a system command or a call in a protected folder.
A tool its plugin's manifest does not describe never runs: the gate refuses it with no question, in every mode and whatever a rule says ([ADR-0053](../decisions/ADR-0053-undescribed-tools-refused.md), JAR-199).

## Notices

Status: **partly built**: the core publishes its own notices (a failed model switch, JAR-43); a plugin's notices are relayed by the plugin host (JAR-174, JAR-175), and saying a spoken notice as a turn of its own is still planned.

Notices (`notice`) tell the user something without being asked: a plugin disabled after three crashes, an update ready, or a plugin's notification, sent by its MCP server as `notifications/jarvis/notice` with the `notify` permission.
A plugin's notice can carry buttons that run its own tools (`tool.run`, announced and validated like any call), and a tag: a later notice with the same tag replaces it, and `notifications/jarvis/notice_clear` closes it (`notice.closed`).

When `spoken`, Jarvis says it as a turn of its own (`UserInput::Notice`), written by the core without the model, once no turn runs and the user is not speaking, then keeps listening for the follow-up window.
Quiet hours and the voice cut keep it silent. Plugins get the turn id in `_meta["jarvis/turnId"]` of each `tools/call`, to join logs (ENF-10).

**Reminders** are a built-in plugin, `jarvis.reminders`, not the core (spec §5, principle 1; **built** in JAR-38 for its engine side): it stores them, gives the model `reminders.*` tools (create, list, update, done, snooze, cancel; one-off or repeating by day, weekday, chosen weekdays, a day of the month — the month's last day when shorter — or a year, the same local hour across a daylight-saving change), rings them as notices with « C'est fait » and « Plus tard » and a tag per reminder, clears the notice with `notifications/jarvis/notice_clear` once answered, and rings the missed ones together when its server starts.
`TurnContext` carries the current time and time zone so the model turns « demain à 9 h » into a date; the plugin keeps the local date and time and the IANA zone it is given.
Its data is `reminders.json` under `<data folder>/plugins/jarvis.reminders/`, written on a temporary file, synced and renamed into place. Its view in the HUD is its widget, still to build;
saying a plugin's spoken notice as a turn of its own is still planned above.

The model can also open a HUD view (`ui.show`: full screen, orb, settings, history), for « Jarvis, plein écran ». A widget belongs to its plugin, which opens it itself.
The core's tools are `ui.show`, `load_skill`, `settings.get` and `settings.set` (`CORE_TOOLS`, see « Settings »); the loop offers `ui.show` and checks the view, and the orchestrator publishes `ui.show { view }` (JAR-47).
The core also gives the model `memory.remember` (JAR-177) and, when the build has a plugin, `plugins.enable` (JAR-176). It gives it no tool that acts on listening ([ADR-0083](../decisions/ADR-0083-rest-and-pause-on-request.md)): only the user pauses it.

## Settings

The settings screen reads and writes `CoreSettings` (`settings.get` / `settings.update`, with a revision like the permission settings): answer language, silence after « Jarvis » alone before rest (`idleTimeoutMs`, §6.1, 8 s), automatic pause of a conversation (`autoPauseMs`, EF-28, 1 min), follow-up window (`followUpMs`, 20 s), waking on the name (`wakeWord`; `wakeThreshold` is kept but has no effect since ADR-0080), microphone (`audio.devices`), voices by language, thinking mode, quiet hours, update check, update channel (`updateChannel`: the stable releases only, or the beta's first and then the stable ones, JAR-254), reduced motion, echo cancellation (`echoCancellation`, on by default, off for a headset or hardware that cancels echo itself, JAR-103; read by the listening thread once JAR-15 builds it), the keys of the global shortcuts (`shortcut.set`, see « Start of Jarvis »).
Plugin settings (`plugin.settings`) and permission settings (`permission.settings`) have their own commands.
Voice off (EF-14) is global and kept across sessions ([ADR-0026](../decisions/ADR-0026-voice-output-kept-in-config.md), **built**, JAR-102): the shell reads `voiceOutput` at start, and the orchestrator applies each `voice.output` at once (cutting the voice calls `tts.stop()`), then records it through the `SettingsStore` port.
`jarvis-storage`'s `ConfigStore` implements it beside `ProfileStore`, one record of `config.toml` at a time, each editing only its key with `toml_edit` so comments and left-out keys stay.
A record that fails leaves the change in use for the session and shows a notice. Turning the voice back on speaks only the sentences that come next, never past answers; a voice that refuses a sentence is not asked again in that turn.
A key missing from the `settings` of `config.toml` takes its default, so a file saved by an older Jarvis stays readable, table by table (`[settings.shortcuts]` holding `wake` only keeps the other two defaults);
a present value is kept, so a file saved with the old 6 s follow-up keeps it. `settings.update` still needs every field.

The settings commands are **built** (JAR-149). The orchestrator keeps the `CoreSettings` in use (`OrchestratorConfig::settings`); `settings.get` reads them.
`settings.update` checks everything before anything applies: the revision the client read (`conflict` otherwise), each value on its own (`CoreSettings::check` in the protocol: sensitivity 0 to 100, no listening delay of 0, quiet hours inside the day), the shortcuts' keys unchanged (only `shortcut.set` changes them, once the system accepts them; the shell tells the orchestrator the keys it accepted, `shortcut_changed`, so `settings.get` reads them), and a new microphone among those the voice lists.
Then the new settings apply at once with the next revision: the answers' language and thinking mode from the next turn, the listening timers from the next window, the voice off at once (`voice.output` is published and the voice stopped), and the voice's own settings through `VoiceLink::configure` (waking on the name, microphone, echo cancellation, voices; given the settings in use when it runs, and a refusal shows a notice);
`settings.changed` follows, as after `voice.output` (when its value changes) and `shortcut.set`, published under the lock that changes the settings, so clients get them in revision order.
No lock is held across the checks: an update checked while another change applied is refused with `conflict`, so a slow record never delays a voice cut.
The record writes, through `SettingsStore::save_settings`, only the keys that differ from what the file holds, which the store reads and compares itself: each with `toml_edit`, the comments and left-out keys kept, a table the file holds (`[settings.voices]`) edited key by key, a value set to `None` removed;
never `revision` nor the shortcuts. A record that fails leaves the settings in use, shows a notice, and the next change writes both. `audio.devices` answers the voice's `input_devices()`, empty while the voice has not started.
`voice.list` (JAR-171, built) answers the voice's `voices()`: the models of `models.lock` with a `[models.voice]` table, in its order, each with its id (the value of `CoreSettings.voices`), language, the `name` the manifest gives it, and whether it is installed (`Model::is_installed_in`: an archive's folder records its SHA-256, a plain file has its size; no hashing at each listing);
the voice reads them from its parts, off the async threads, before it has started too; a folder that cannot be read refuses the list (`voice_unavailable`), never shows the voice as missing.
`voice.test { lang }` says a short sentence in `lang` (« Bonjour, je suis Jarvis. Voici ma voix. ») with the voice chosen for it, under an id of its own, never a turn's (as « répète », JAR-114), then ends that id;
it stops nothing, so it waits behind what the voice is saying;
it is refused with the reason (`invalid_argument`, « Je n'ai pas fini de répondre. ») while a turn runs, which goes on, the running turn's lock held from that check to the queued sentence so no turn starts between them;
and said with the voice cut too, since the user asked to hear it (the ticket's proposal, JAR-171).
Its speech is no answer: its id carries a `voice-test:` prefix no turn's has, so its `tts.started` / `tts.ended` are known as a test's whenever they come, however many tests are queued (JAR-225), and they leave the listening timers alone, so no follow-up window opens after it.
A voice that cannot say it, or voices that cannot be read, refuse with `voice_unavailable` and a reason in the settings' language, the voice's own error going to the log only.
`settings.update` takes a changed voice only if `voices()` lists it for its language, installed (`invalid_argument` otherwise): the voice would refuse it only after the settings applied and were recorded, and an unknown voice in `config.toml` would keep every voice from starting at the next launch.
`theme.select` takes a `Theme`: the Jarvis colors, dark or light (the light set of JAR-132), are published (`theme.changed`) and recorded in `config.toml`'s `[theme]` (`SettingsStore::save_theme`);
the `EventBus` starts on the recorded theme, so `status` reads it before any change; `[theme]` takes its defaults key by key like `[settings]`, and a plugin's colors written there are ignored at start, with a warning.
A plugin's colors are refused (`unknown_plugin`) until the plugin host exists (JAR-7).

The model reads and changes the settings too (JAR-192, built, [ADR-0052](../decisions/ADR-0052-settings-changed-by-the-model.md)): the core's tools `settings.get` (every setting it may change, its value and what it takes, the microphones, voices and profiles) and `settings.set { key, value }`, parsed into a flat struct with `deny_unknown_fields`, the value read by the setting's own type.
`jarvis-core`'s `settings_tool/table.rs` is the whole list of what it can change; the permissions and the plugins are not in it, and a `settings.set` of anything else is refused by the gate with no card.
Direct: language, spoken answers, voices, theme, model profile, thinking mode, microphone, waking on the name, quiet hours, reduced motion, telemetry shown, the wake and pause shortcuts.
Asked on a card each time, in every validation mode and whatever a rule allows, never « always »: `memory` (privacy), `autoUpdateCheck` and `updateChannel` (both choose what is downloaded from GitHub), and what keeps the microphone listening or takes the way to stop Jarvis (JAR-200, [ADR-0055](../decisions/ADR-0055-listening-settings-asked.md)): `idleTimeoutMs`, `followUpMs`, `autoPauseMs`, `echoCancellation`, `shortcutStop`.
The model may not ask for a delay above ten times its default (80 s, 200 s, 600 s): refused before any card; the settings screen has no such ceiling.
Each change takes the HUD's own path (`settings.update`, `voice.output`, `theme.select`, `profile.select`, `shortcut.set` through the `ShortcutKeys` port the shell implements), and a notice says what changed and how to undo it.
`settings.set` never gives the wake or pause shortcut the keys the stop shortcut is set to, nor the stop shortcut the keys another is set to, registered or not (JAR-214, [ADR-0059](../decisions/ADR-0059-stop-keys-and-readable-setting-card.md)).
On the plan and its card, a change reads in words, never the key and the raw value: the setting's name, the new value and the one before, delays in seconds, in the turn's language (`PlanFacts`: the loop gives the gate the turn's language and the values in use).
The profile switches once the answer is given, never during it, and not after an interrupted answer.
One change is pending at a time: the last profile asked for wins, asking for the one in use cancels it, and nothing is locked while the new model loads (JAR-208).
The agent loop reaches the orchestrator, made after it, through a `SettingsLink`.
