// The map of outside crates and the violations still pending, read by
// `../check-crate-responsibilities.mjs` (JAR-272).
//
// A leaf on purpose: the check's report functions take these arrays as
// parameters with these as defaults, so a test can judge another map without
// naming this one. Split out of the script when the file passed 500 lines
// (JAR-288, docs/rules/build-and-docs.md, « Check file length before you finish »).

/**
 * The modules that own each outside crate, by workspace package:
 * `{ pkg, crate, module, reason }`. `module` and every module under it may
 * use `crate`; no other module of any package may. An entry is removed when
 * the crate it names is no longer used there (`staleEntries`).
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
    reason: "ADR-0026 and JAR-245: `config.toml` edited key by key, the user's comments kept",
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
    reason: "JAR-197 and ADR-0056: `permissions.toml` edited in place, its rules kept",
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
    crate: "sysinfo",
    module: "jarvis_models::space",
    reason: "JAR-37: the free disk space a download needs",
  },

  // The voice's engines: sound devices, AEC3, resampling, VAD, recognition,
  // synthesis and the wake word's ONNX Runtime (AGENTS.md names `sherpa-onnx`
  // in the voice's engine modules).
  {
    pkg: "jarvis-voice",
    crate: "cpal",
    module: "jarvis_voice::capture::system",
    reason: "ADR-0038 (JAR-92): the microphone through the system's audio backend",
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
    reason: "JAR-103: the FFT resampler to 16 kHz, `FixedSync::Both`",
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
    module: "jarvis_voice::tts::engine::sherpa",
    reason: "ADR-0032: the sherpa-onnx speech engines (Coqui, Kokoro, Supertonic)",
  },
  {
    pkg: "jarvis-voice",
    crate: "ort",
    module: "jarvis_voice::wake::openwakeword",
    reason: "ADR-0040: openWakeWord's models through ONNX Runtime",
  },
  {
    pkg: "jarvis-voice",
    crate: "ort",
    module: "jarvis_voice::wake::runtime",
    reason: "JAR-178: ONNX Runtime loaded by absolute path before any `ort` call",
  },
  {
    pkg: "jarvis-voice",
    crate: "libloading",
    module: "jarvis_voice::wake::runtime",
    reason: "JAR-178: the ONNX Runtime library loaded from its path",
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
    reason: "ADR-0035: the voice threads' priority on Windows, without unsafe of our own (JAR-311)",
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

  // Web search: the only module of the plugin that reaches the network.
  {
    pkg: "jarvis-websearch",
    crate: "reqwest",
    module: "jarvis_websearch",
    reason: "JAR-24: DuckDuckGo searched and a page read over HTTP",
  },

  // The CLI's logger: its own stderr edge, as `jarvis-storage` owns the
  // application's logger.
  {
    pkg: "jarvis-cli",
    crate: "tracing_subscriber",
    module: "jarvis::logs",
    exact: true,
    reason: "JAR-286: the CLI builds its stderr logger and applies the application's `RUST_LOG` level rule",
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
    reason: "JAR-138: the one Tauri command, `command`, and its event feed",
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
    module: "jarvis_shell_lib::shortcuts::plugin",
    reason: "JAR-109: Tauri's global-shortcut plugin registered from Rust",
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
    reason: "ADR-0066 and JAR-254: the updater adapter",
  },
  {
    pkg: "jarvis-shell",
    crate: "tauri_plugin_global_shortcut",
    module: "jarvis_shell_lib::shortcuts::plugin",
    reason: "JAR-109: the global shortcuts registered from Rust, never the HUD",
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
    reason: "JAR-195: the CPU probe of the telemetry",
  },
  {
    pkg: "jarvis-shell",
    crate: "nvml_wrapper",
    module: "jarvis_shell_lib::gpu::nvml",
    platforms: ["windows", "linux"],
    reason: "JAR-166: NVIDIA's NVML read from the driver at run time",
  },
  {
    pkg: "jarvis-shell",
    crate: "known_folders",
    module: "jarvis_shell_lib::system_paths",
    platforms: ["windows"],
    reason: "JAR-8: the Windows Known Folders API, never an environment variable",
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
    crate: "windows_core",
    module: "jarvis_writing::selection::windows::uia",
    platforms: ["windows"],
    reason: "JAR-25: UI Automation for the selected text, through `windows`' re-exported types",
  },
  {
    pkg: "jarvis-writing",
    crate: "windows_result",
    module: "jarvis_writing::selection::windows::clipboard",
    platforms: ["windows"],
    reason: "JAR-25: the clipboard's Windows error type, through `windows`' re-export",
  },
  {
    pkg: "jarvis-screen",
    crate: "windows_capture",
    module: "jarvis_screen::capture::windows",
    platforms: ["windows"],
    reason: "JAR-25: Windows Graphics Capture for a zone of the screen",
  },

  // The bench is a development tool outside the application (docs/architecture.md):
  // its whole crate may use the instruments it measures with.
  {
    pkg: "jarvis-bench",
    crate: "sherpa_onnx",
    module: "jarvis_bench",
    reason: "docs/architecture.md: the bench replays models through sherpa-onnx (JAR-83)",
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
    reason: "JAR-83: `stress-ng` started and killed with its tree during a measure",
  },
  {
    pkg: "jarvis-bench",
    crate: "sysinfo",
    module: "jarvis_bench",
    reason: "JAR-42 and JAR-195: the CPU, memory and process readings of a measure",
  },
];

/**
 * Uses that break the map today, each with its reason and the change that
 * removes it. The check tolerates exactly the module it names and fails
 * once that use is gone, so the entry goes with the change (ADR-0041).
 */
export const PENDING = [];
