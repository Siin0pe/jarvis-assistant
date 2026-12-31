// The map of outside crates, read by `../check-crate-responsibilities.mjs`.
//
// A leaf on purpose: the check's report functions take this array as a
// parameter with it as the default, so a test can judge another map without
// naming this one.

/**
 * The modules that own each outside crate, by workspace package:
 * `{ pkg, crate, module, reason }`. `module` and every module under it may
 * use `crate`; no other module of any package may. An entry whose module does
 * not use the crate fails the check (`staleEntries`).
 */
export const RESPONSIBILITIES = [
  // Storage: SQLite under `database/`, the system credential store in
  // `secrets`, the log files in `logs`, and `config.toml` edited key by key.
  {
    pkg: "jarvis-storage",
    crate: "rusqlite",
    module: "jarvis_storage::database",
    reason: "docs/rules/code.md, « Edges hold the outside »: `rusqlite` only under `database/`",
  },
  {
    pkg: "jarvis-storage",
    crate: "rusqlite_migration",
    module: "jarvis_storage::database",
    reason: "ADR-0012: the released migrations run from `database.rs`, never edited",
  },
  {
    pkg: "jarvis-storage",
    crate: "keyring_core",
    module: "jarvis_storage::secrets",
    reason: "ADR-0014 and spec §6.6: secrets in the system credential store, never on disk or in a log",
  },
  {
    pkg: "jarvis-storage",
    crate: "windows_native_keyring_store",
    module: "jarvis_storage::secrets",
    platforms: ["windows"],
    reason: "ADR-0014: the Windows Credential Manager store",
  },
  {
    pkg: "jarvis-storage",
    crate: "dbus_secret_service_keyring_store",
    module: "jarvis_storage::secrets",
    platforms: ["linux"],
    reason: "ADR-0014: the Secret Service store over the session bus",
  },
  {
    pkg: "jarvis-storage",
    crate: "apple_native_keyring_store",
    module: "jarvis_storage::secrets",
    platforms: ["macos"],
    reason: "ADR-0014: the login Keychain store",
  },
  {
    pkg: "jarvis-storage",
    crate: "rolling_file",
    module: "jarvis_storage::logs::files",
    reason: "spec §6.6: the log rotates at 10 MB and keeps 5 files",
  },
  {
    pkg: "jarvis-storage",
    crate: "tracing_appender",
    module: "jarvis_storage::logs",
    reason: "spec §6.6: lines go through a writer thread to the rotating file",
  },
  {
    pkg: "jarvis-storage",
    crate: "tracing_subscriber",
    module: "jarvis_storage::logs",
    reason: "spec §6.6 and ENF-10: the JSON lines and the filter that keeps a turn's span",
  },
  {
    pkg: "jarvis-storage",
    crate: "toml_edit",
    module: "jarvis_storage::config_store",
    reason: "ADR-0026: `config.toml` edited key by key, the user's comments kept",
  },
  {
    pkg: "jarvis-storage",
    crate: "toml_edit",
    module: "jarvis_storage::config::edit",
    reason: "ADR-0026: the one place a value is set in a parsed `config.toml`",
  },
  {
    pkg: "jarvis-storage",
    crate: "toml_edit",
    module: "jarvis_storage::permissions",
    reason: "ADR-0056: `permissions.toml` edited in place, its rules kept",
  },

  // The model server: the only module that speaks HTTP to llama-server.
  {
    pkg: "jarvis-model",
    crate: "reqwest",
    module: "jarvis_model::chat",
    reason: "ADR-0015: the chat adapter is the agent loop's HTTP edge to llama-server",
  },
  {
    pkg: "jarvis-model",
    crate: "reqwest",
    module: "jarvis_model::health",
    reason: "ADR-0013: `/health` probed through HTTP",
  },
  {
    pkg: "jarvis-model",
    crate: "reqwest",
    module: "jarvis_model::manager",
    reason: "ADR-0013: the supervisor's health client",
  },

  // Verified model downloads: the HTTP client, and the free disk it reads.
  {
    pkg: "jarvis-models",
    crate: "reqwest",
    module: "jarvis_models::download",
    reason: "ADR-0047: each file downloaded and resumed over HTTP",
  },
  {
    pkg: "jarvis-models",
    crate: "reqwest",
    module: "jarvis_models::install",
    reason: "ADR-0047: the installer reads a model's size through its HTTP HEAD",
  },
  {
    pkg: "jarvis-models",
    crate: "fs4",
    module: "jarvis_models::space",
    reason: "the free disk space a download needs",
  },

  // The voice's engines: sound devices, AEC3, resampling, VAD, recognition,
  // synthesis (AGENTS.md names `sherpa-onnx` in the voice's engine modules).
  {
    pkg: "jarvis-voice",
    crate: "cpal",
    module: "jarvis_voice::capture::system",
    reason: "ADR-0038: the microphone through the system's audio backend",
  },
  {
    pkg: "jarvis-voice",
    crate: "cpal",
    module: "jarvis_voice::tts::output",
    reason: "ADR-0032: the loudspeaker through the system's audio backend",
  },
  {
    pkg: "jarvis-voice",
    crate: "sonora",
    module: "jarvis_voice::aec::canceller",
    reason: "ADR-0036: WebRTC's AEC3 through its Rust port",
  },
  {
    pkg: "jarvis-voice",
    crate: "rubato",
    module: "jarvis_voice::resample",
    reason: "the FFT resampler to 16 kHz, `FixedSync::Both`",
  },
  {
    pkg: "jarvis-voice",
    crate: "rubato",
    module: "jarvis_voice::tts::output::resample",
    reason: "ADR-0032: a sentence resampled to the device's rate",
  },
  {
    pkg: "jarvis-voice",
    crate: "sherpa_onnx",
    module: "jarvis_voice::silero",
    reason: "ADR-0033: Silero VAD v6.3 through sherpa-onnx",
  },
  {
    pkg: "jarvis-voice",
    crate: "sherpa_onnx",
    module: "jarvis_voice::stt::transducer",
    reason: "ADR-0034: the streaming transducer recognition through sherpa-onnx",
  },
  {
    pkg: "jarvis-voice",
    crate: "sherpa_onnx",
    module: "jarvis_voice::stt::second_pass",
    reason: "ADR-0100: the offline second pass (Canary, Parakeet) through sherpa-onnx",
  },
  {
    pkg: "jarvis-voice",
    crate: "pocket_tts",
    module: "jarvis_voice::tts::engine::pocket",
    reason: "ADR-0042: Kyutai's Pocket TTS through the vendored model code",
  },
  {
    pkg: "jarvis-voice",
    crate: "xn",
    module: "jarvis_voice::tts::engine::pocket",
    reason: "ADR-0042: Pocket's kernels and its int8/f32 choice",
  },
  {
    pkg: "jarvis-voice",
    crate: "rustix",
    module: "jarvis_voice::priority::system",
    platforms: ["linux"],
    reason: "ADR-0035: the voice threads' nice value and `RLIMIT_NICE` on Linux",
  },
  {
    pkg: "jarvis-voice",
    crate: "thread_priority",
    module: "jarvis_voice::priority::system",
    platforms: ["windows"],
    reason: "ADR-0035: the voice threads' priority on Windows, without unsafe of our own",
  },
  {
    pkg: "jarvis-voice",
    crate: "dbus",
    module: "jarvis_voice::priority::system",
    platforms: ["linux"],
    reason: "ADR-0035: rtkit asked for the voice's priority over D-Bus",
  },

  // The process adapter: `process-wrap` gives a child that dies with Jarvis,
  // with its whole tree (ADR-0017, ADR-0020).
  {
    pkg: "jarvis-process",
    crate: "process_wrap",
    module: "jarvis_process",
    reason: "ADR-0017: the job object, process group and thread-death wrapper",
  },

  // Connections (ADR-0102): the MCP servers online and their sign-in, the
  // only modules of the MCP client that reach the network or the browser.
  {
    pkg: "jarvis-plugins",
    crate: "reqwest",
    module: "jarvis_plugins::connection",
    reason: "ADR-0102: a connection's server reached over Streamable HTTP, rmcp's transport on reqwest",
  },
  {
    pkg: "jarvis-plugins",
    crate: "open",
    module: "jarvis_plugins::connection::browser",
    reason: "ADR-0102: the sign-in page opened in the default browser (RFC 8252 §4.1)",
  },

  // Web search: the only module of the plugin that reaches the network.
  {
    pkg: "jarvis-websearch",
    crate: "reqwest",
    module: "jarvis_websearch",
    reason: "DuckDuckGo searched and a page read over HTTP",
  },

  // Weather: the only module of the plugin that reaches the network.
  {
    pkg: "jarvis-weather",
    crate: "reqwest",
    module: "jarvis_weather::client",
    reason: "ADR-0185: Open-Meteo asked over HTTPS for the city the user typed",
  },
  // Outlook: the only module of the plugin that reaches Microsoft Graph.
  {
    pkg: "jarvis-outlook",
    crate: "reqwest",
    module: "jarvis_outlook::graph",
    reason: "ADR-0189: Microsoft Graph reached over HTTPS for the user's linked Outlook account",
  },
  // Google: the only module of the plugin that reaches Google's MCP servers.
  {
    pkg: "jarvis-google",
    crate: "reqwest",
    module: "jarvis_google::fetch",
    reason: "JAR-728: Google's MCP servers reached over HTTPS with the account's short token",
  },


  // Mail: the only modules of the plugin that open a connection, through
  // the system's TLS.
  {
    pkg: "jarvis-mail",
    crate: "reqwest",
    module: "jarvis_mail::discovery",
    reason: "ADR-0162: Thunderbird's autoconfig database asked over HTTPS when no server is typed",
  },
  {
    pkg: "jarvis-mail",
    crate: "tokio_native_tls",
    module: "jarvis_mail::imap::tls",
    reason: "the IMAP server reached over implicit TLS (RFC 8314), its certificate checked by the system",
  },
  {
    pkg: "jarvis-mail",
    crate: "lettre",
    module: "jarvis_mail::smtp",
    reason: "the SMTP server that sends a mail the user approved, over TLS checked by the system",
  },

  // The CLI's logger: its own stderr edge, as `jarvis-storage` owns the
  // application's logger.
  {
    pkg: "jarvis-cli",
    crate: "tracing_subscriber",
    module: "jarvis::logs",
    exact: true,
    reason: "the CLI builds its stderr logger and applies the application's `RUST_LOG` level rule",
  },

  // The shell's outside: Tauri's windows and the system integrations behind
  // their own modules.
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib",
    exact: true,
    reason: "ADR-0005: the root builds the Tauri application",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::bridge",
    reason: "the one Tauri command, `command`, and its event feed",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::connection_consent",
    reason: "ADR-0181: native confirmation dialog before recording a local MCP program",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri_plugin_dialog",
    module: "jarvis_shell_lib::connection_consent",
    reason: "ADR-0181: native confirmation dialog before recording a local MCP program",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::hud_windows",
    reason: "ADR-0044 and ADR-0049: the HUD's two windows",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::pasted_image",
    reason: "ADR-0126: the command that saves a pasted image where the user says",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri_plugin_dialog",
    module: "jarvis_shell_lib::pasted_image",
    reason: "ADR-0126: the save dialog, opened from Rust and never by the page",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::shortcuts::plugin",
    reason: "Tauri's global-shortcut plugin registered from Rust",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::tray",
    reason: "ADR-0048: the notification-area icon and its menu",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri",
    module: "jarvis_shell_lib::updates",
    reason: "ADR-0066: the updater adapter",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri_plugin_global_shortcut",
    module: "jarvis_shell_lib::shortcuts::plugin",
    reason: "the global shortcuts registered from Rust, never the HUD",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri_plugin_updater",
    module: "jarvis_shell_lib::updates",
    reason: "ADR-0066: one updater per release channel",
  },
  {
    pkg: "jarvis-shell",
    crate: "auto_launch",
    module: "jarvis_shell_lib::autostart::system",
    reason: "ADR-0050: start with the computer, the current user's entry only",
  },
  {
    pkg: "jarvis-shell",
    crate: "sysinfo",
    module: "jarvis_shell_lib::cpu",
    reason: "the CPU probe: the telemetry's load, the journey's processor and memory",
  },
  {
    pkg: "jarvis-files",
    crate: "dua_trash",
    module: "jarvis_files::bin",
    reason: "the system's recycle bin, where a folder deleted with its content goes (ADR-0130)",
  },
  {
    pkg: "jarvis-files",
    crate: "sysinfo",
    module: "jarvis_files::drives",
    reason: "the drives `files.drives` lists, as « Ce PC » shows them",
  },
  {
    pkg: "jarvis-shell",
    crate: "nvml_wrapper",
    module: "jarvis_shell_lib::gpu::nvml",
    platforms: ["windows", "linux"],
    reason: "NVIDIA's NVML read from the driver at run time",
  },
  {
    pkg: "jarvis-shell",
    crate: "wmi",
    module: "jarvis_shell_lib::gpu::wmi",
    platforms: ["windows"],
    reason: "Windows' counters of the card Vulkan computes on (ADR-0125)",
  },
  {
    pkg: "jarvis-shell",
    crate: "known_folders",
    module: "jarvis_shell_lib::system_paths",
    platforms: ["windows"],
    reason: "the Windows Known Folders API, never an environment variable",
  },

  // The study plugin opens the document it wrote with the system's program,
  // from one module.
  {
    pkg: "jarvis-study",
    crate: "open",
    module: "jarvis_study::opening",
    reason: "a written document opens with the program the system gives its type, never a command line built here",
  },

  // The plugins whose subject is an OS API or a window capture. The `windows`
  // crate re-exports the types of `windows-core` and `windows-result`, which
  // are the crates an item resolves to (`cargo modules` on the Windows target).
  {
    pkg: "jarvis-office",
    crate: "windows_core",
    module: "jarvis_office::com",
    platforms: ["windows"],
    reason: "ADR-0065: COM and IDispatch to the open Office application, through `windows`' re-exported types",
  },
  {
    pkg: "jarvis-writing",
    crate: "uiautomation",
    module: "jarvis_writing::selection::windows::uia",
    platforms: ["windows"],
    reason: "UI Automation for the selected text, without unsafe code of the plugin's own",
  },
  {
    pkg: "jarvis-writing",
    crate: "clipboard_win",
    module: "jarvis_writing::selection::windows::clipboard",
    platforms: ["windows"],
    reason: "the Windows clipboard, read, written and put back without unsafe code of the plugin's own",
  },
  {
    pkg: "jarvis-writing",
    crate: "winsafe",
    module: "jarvis_writing::selection::windows::clipboard",
    platforms: ["windows"],
    reason: "the copy keys sent to the application that holds the selection",
  },
  {
    pkg: "jarvis-writing",
    crate: "winsafe",
    module: "jarvis_writing::selection::windows::focus",
    platforms: ["windows"],
    reason: "the focus given back to the window that holds the selection",
  },
  {
    pkg: "jarvis-desktop",
    crate: "known_folders",
    module: "jarvis_desktop::windows::apps",
    platforms: ["windows"],
    reason: "the Start menu's folders from the Known Folders API, never an environment variable",
  },
  {
    pkg: "jarvis-desktop",
    crate: "winsafe",
    module: "jarvis_desktop::windows::window",
    platforms: ["windows"],
    reason: "the open windows, listed and brought to the front without unsafe code of the crate's own (ADR-0147)",
  },
  {
    pkg: "jarvis-system",
    crate: "calculette",
    module: "jarvis_system::calculate",
    reason: "the calculations, exact and with their units",
  },
  {
    pkg: "jarvis-system",
    crate: "sysinfo",
    module: "jarvis_system::readings",
    reason: "the disks, processor, memory and programs the model asks about",
  },
  {
    pkg: "jarvis-music",
    crate: "nowplaying",
    module: "jarvis_music::players::system",
    reason: "ADR-0158: the players the system lists, through its media controls",
  },
  {
    pkg: "jarvis-screen",
    crate: "windows_capture",
    module: "jarvis_screen::capture::windows",
    platforms: ["windows"],
    reason: "Windows Graphics Capture for a zone of the screen",
  },
  {
    pkg: "jarvis-screen",
    crate: "display_info",
    module: "jarvis_screen::capture::windows",
    platforms: ["windows"],
    reason: "the screens, their names and places, read without unsafe of the plugin's own",
  },

  // The bench is a development tool outside the application (docs/architecture.md):
  // its whole crate may use the instruments it measures with.
  {
    pkg: "jarvis-bench",
    crate: "sherpa_onnx",
    module: "jarvis_bench",
    reason: "docs/architecture.md: the version of sherpa-onnx under the recognizer, written in the bench's reports",
  },
  {
    pkg: "jarvis-bench",
    crate: "pocket_tts",
    module: "jarvis_bench",
    reason: "ADR-0042: the Kyutai Pocket engine measured by `--engine kyutai-pocket`",
  },
  {
    pkg: "jarvis-bench",
    crate: "xn",
    module: "jarvis_bench",
    reason: "ADR-0042: Pocket's kernels and threads, as the voice runs them",
  },
  {
    pkg: "jarvis-bench",
    crate: "process_wrap",
    module: "jarvis_bench",
    reason: "`stress-ng` started and killed with its tree during a measure",
  },
  {
    pkg: "jarvis-bench",
    crate: "sysinfo",
    module: "jarvis_bench",
    reason: "the CPU, memory and process readings of a measure",
  },
];

