# Plugins

The built-in plugins, which are MCP servers, and the host that runs them.

## Plugins

Status: **partly built**: the host, the MCP client and the plugins listed at the end of this page. Built into the build, never installed at runtime ([ADR-0004](../decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).

The application's side is **built** ([ADR-0060](../decisions/ADR-0060-where-the-builds-plugins-are-read.md)).
`jarvis-storage` reads each folder of `plugins/` in the application's resources (a development build may name another with `JARVIS_PLUGINS_DIR`): its `jarvis-plugin.toml` and its skills, every file resolved inside that folder, two folders of one id both refused. A folder that holds no manifest is no plugin: a line in the log, no notice.
The shell finds each server's program beside Jarvis's executable (a sidecar), applies the user's choice (`[plugins]` of `config.toml`, else `defaultEnabled`) and gives the list to the core's `PluginHost`, which `Jarvis::handle` asks for `plugin.list`, `plugin.enable` and `plugin.disable`.
A plugin that cannot be read is left out with a notice, and Jarvis starts.
The installers ship the plugins of `.github/scripts/plugins-bundle/shipped.mjs` (**built**, [ADR-0077](../decisions/ADR-0077-plugins-shipped-and-installation-guarded.md): every plugin but the test plugin `echo`; each starts as its manifest says, only `reminders` and `websearch` on): the release builds their servers in release, stages them as sidecars and their manifests as resources under `plugins/`, and fails when the built installer lacks one; the CI of a pull request does the same on the NSIS installer and the deb package.
The installation's folders (the executable's, the manifests') are refused by the permission gate like the data folder, so a plugin that writes files cannot change what runs at the next start.
A plugin's `[[settings]]` are **built**: the HUD reads them with `plugin.settings` (a secret's value never leaves the core, only whether it is set) and writes them with `plugin.configure`; the core checks each value against its declaration, records it through `PluginStore` and restarts a running plugin, whose servers get every value, defaults included, as `JARVIS_SETTING_<KEY>` (the key upper-cased, `-` as `_`). Settings Jarvis cannot read keep the plugin from starting, counted as a failed start.
Planned: the widgets, a plugin's theme and the turn hooks, which a manifest may not name while they are not built ([ADR-0062](../decisions/ADR-0062-turn-hooks-refused.md)).

A plugin's **window** is **built** ([ADR-0089](../decisions/ADR-0089-plugin-windows.md)): `[front.window] page` names an `.html` file in a folder of the plugin; the full screen shows a small button on its side for each plugin on with a window, which opens it in the frame of the history and the settings. The shell serves the page's folder under the `jarvis-plugin` scheme (`plugin_windows.rs`) with the page's own CSP, the HUD loads it in a `sandbox="allow-scripts"` frame (`function-window/`), forwards it the events of its plugin's calls and the HUD's colour tokens, and sends its `tool.run` with the plugin's id set by the HUD. `tool.run` starts a turn whose engine runs that one call through the gate, without the model (`agent/run/action.rs`). The reminders' window lists, adds, marks done and moves the reminders.

Popup surfaces are **built in the core** ([ADR-0067](../decisions/ADR-0067-plugin-popups.md)): a manifest declares `[[front.popups]]` with a surface from the protocol's closed list (`sources`, `screen_look`, `file_change`, `mail_template`, `office_changes`), `PluginHost::show_popup` checks the declaration, the plugin's state and the typed data (`PopupSurface::check`) and publishes `popup.shown` with a closed `PrivacyNote`, and the HUD's `popup.close` ends it with `popup.closed`.
A surface's buttons are `tool.run` of the plugin. The HUD reads `popup.shown` and draws the typed surface (built); planned: the plugin server's way to ask for a popup.

The MCP client is **built** ([ADR-0046](../decisions/ADR-0046-plugin-servers-client.md)): the core reaches a plugin's servers through the protocol's `McpLauncher` and `McpSession` port, which `jarvis-plugins`' `StdioLauncher` implements with `rmcp` over the server's stdio, each server a `jarvis-process` child that dies with Jarvis.
A call carries the turn's id in `_meta["jarvis/turnId"]`; a cancel tells the server (`notifications/cancelled`) and returns straight away;
a crash, an exit or a closed connection is reported a single time (`ProcessExit`, the status apart from the last error line, never logged); a plugin's notices go to a bounded queue the core gives, a notice past it dropped and logged.
The test plugin `plugins/echo` runs the client against a real process. The core's `ToolRegistry` and `PluginHost` are **built**.
The registry is the agent loop's `ToolExecutor`: it starts a plugin's servers through the launcher, refuses two plugins listing one tool, runs each call on the server that listed it and tells the host when a server stops on its own.
The host takes the plugins the application read (`BuiltinPlugin`, the core reads no file), starts the enabled ones each on its own task, answers `plugin.list`, `plugin.enable` and `plugin.disable` without restart, records the choice through the `PluginStore` port, and publishes each `plugin.state`.
A crash, or a start that fails or takes more than 30 s, restarts the plugin up to three times (§6.4), the count forgotten after 10 min running;
then it is `failed`, and a notice says so and asks whether to restart it, aloud during a conversation when the answers are (`voice.output`), else only shown.
The core tool `plugins.list` (« liste les plugins installés ») gives the model what `plugin.list` gives, read only.
« oui, relance-le » or the core tool `plugins.enable` (« réactive le plugin Mail ») runs `plugin.enable`;
a plugin given up again within 10 min of it is not asked about again ([ADR-0061](../decisions/ADR-0061-plugins-restarted-by-voice.md)). A panic in a plugin's task gives it up too, so it is never left `starting`.
A plugin the user disables meanwhile is not reported as failed. `plugin.enable` starts a failed plugin again with its restarts counted anew. `PluginHost::shutdown` stops every plugin as Jarvis exits.
The plugins' notices are shown only for a plugin with the `notify` right, in the settings' language (a plugin sends its text and its buttons in English and French, [ADR-0082](../decisions/ADR-0082-summaries-and-plugin-notices-in-each-language.md)), said aloud only when the answers are; a tagged notice's id comes from its plugin and tag, so a tag replaces its previous notice with nothing kept per tag.

The screen plugin is **built**: `jarvis.screen` (`plugins/screen`) gives the model `screen.look { x, y, width, height }`.
The four values are a zone in pixels from the primary screen's top-left corner, parsed into a flat struct with `deny_unknown_fields`; leaving all four out looks at the whole primary screen.
A partial zone, a zero size, a start before the screen, a zone that leaves it, and an unknown field are refused before the image is sent.
The result is an MCP image content (`image/png`), the path EF-09 sends a capture to the vision projector on;
the tool is `readOnly` and its output is `untrustedOutput`, so a step the model asks after reading the screen is flagged on the card (ADR-0030). Windows captures through Windows Graphics Capture (`windows-capture`, MIT);
Linux and macOS refuse with a reason, their port (X11 and the PipeWire portal, ScreenCaptureKit) being planned, and choosing the zone by drawing it above the screen (the screen popup) is planned: the zone comes from the tool's arguments.
Since the model chooses the zone and a read-only look asks no card, the plugin is off until the user turns it on in « Fonctions ».

A plugin contributes to up to three surfaces:

| Surface | What it brings | Runs as |
|---|---|---|
| Engine | MCP server (tools), Markdown skills, turn hooks (planned, refused while not built), tool policies (confirmation, read-only, summary in English and French, path arguments) | Child process launched by the plugin host |
| Front | Widgets in `panel.left`, `panel.right`, `dock.bottom`, `overlay.toast`; each declares the events it receives and the commands it may send | Web Component in a sandboxed iframe |
| Interface | A theme (closed list of colour tokens) the user may select; radial menu entries that send a prompt, run a tool or open a widget | Declarative data |
| Settings | Typed settings filled in the HUD (`plugin.settings`, `plugin.configure`) | Passed to the MCP servers as `JARVIS_SETTING_<KEY>`; secrets in the system credential store |

Widgets see only what they need: tool and card events for their own plugin's calls, the conversation (`turn.started`, `turn.delta`) only with the `conversation` right, states and telemetry freely.
They may send `turn.submit`, `turn.interrupt`, `speech.stop`, `listen.wake` and `tool.run`, as declared; the widget host refuses anything else and sets the plugin id of `tool.run` itself.
A tool run from a widget or the radial menu starts a turn and is announced and validated like any other call.

Built: `jarvis.websearch`, `jarvis.files` ([ADR-0063](../decisions/ADR-0063-files-plugin.md)), `jarvis.office` (Word, PowerPoint and Excel: the engine side only; closed `.docx` files, [ADR-0065](../decisions/ADR-0065-office-files-by-path.md); its HUD surface is not built), `jarvis.reminders` (the engine side, its notices, its own file and its window), `jarvis.writing` (the engine side; Linux and macOS answer « unavailable on this system », and the HUD surface, its shortcut and Word's Track Changes route are not built) `jarvis.agenda` ([ADR-0086](../decisions/ADR-0086-agenda-plugin.md): `agenda.list`, `agenda.create`, `agenda.free_slots` and `agenda.import` over the local agenda, one `.ics` file per event or imported calendar in its own folder, and a CalDAV calendar of its settings; an event with attendees goes to the CalDAV server, which sends the invitations, after a card each time; each event said aloud before it starts; Outlook's own calendar is not read; off by default and held back from the installers) and `jarvis.study` (`study.read_course` reads a course PDF, Word `.docx` or PowerPoint `.pptx` page by page, with its source pages, and `study.write_sheet` writes the revision sheet the model composed as a `.docx` through `jarvis-ooxml`, the OOXML crate the office plugin's closed-document editing uses too; `study.write_exercises` writes the exercises and their separate correction as two `.docx`, the correction beside the exercises as `<name>-corrige.docx`, and `study.quiz_start`, `study.quiz_answer` and `study.quiz_score` keep a quiz's questions, current question and score in memory, at most 16 quizzes of 10 questions, the model asking one question per turn and judging the answer; the reader is read-only and untrusted, the writers ask on a card, the quiz has no confirmation reason; off by default).
`jarvis.mail` is **built** for IMAP and SMTP ([ADR-0085](../decisions/ADR-0085-mail-plugin.md)): the engine side, its settings, its own file, its writing templates, drafts and the mail sent; Outlook through COM, the « Modèles d'e-mails » surface of the HUD and a draft saved in the mailbox's drafts folder are not.
`jarvis.websearch` and `jarvis.mail` go on the Internet only when a tool call asks them to, `jarvis.mail` only to the IMAP and SMTP servers of its settings; `jarvis.agenda` reaches only the CalDAV server of its settings, for a tool call and to read the events it says aloud.
`jarvis.websearch` is on by default and needs no API key: `websearch.search` posts to `DuckDuckGo`'s HTML page and gives its first 10 results, `websearch.read` fetches one `http` or `https` page (2 MiB at most, its cleaned text cut at 96 KiB) and returns it as a `resource_link` for the answer's sources, each request bounded by a tool's 30 s and at most 10 redirects; both declare `network`, are `readOnly` (no card) and `untrustedOutput` (ADR-0030).
A search the engine blocks returns a text and a link that opens it in the browser; a page on this machine or a private network is refused with no connection opened: its address is checked as written, at each redirect and where a name is resolved.
The plugin's tools, limits and guard are described in [its README](../../plugins/websearch/README.md); the comparison of engines and the measurements are in [research/websearch.md](../research/websearch.md).
A plugin that crashes is restarted three times, then disabled with a notification.
