// Fails when a module uses an outside crate that is not its responsibility
// (AGENTS.md, « Edges hold the outside »: `rusqlite` only under `database/`,
// `sherpa-onnx` in the voice's engine modules, `tauri` in the shell's plugin
// modules), and when an entry of `RESPONSIBILITIES` or `PENDING` no longer
// applies: an exception that no longer applies is removed, as `#[expect]`
// reports a lint that no longer fires (ADR-0041).
//
// The graph comes from cargo-modules 0.28.0, already installed for
// check-module-cycles.mjs: `cargo modules dependencies` keeps external items
// unless `--no-externs` is given (its `--help`: « Filter out extern items
// from extern crates from graph »), and a module or item it keeps has a
// `uses` edge to the external type, trait, function or macro it names. This
// script attributes each edge to the nearest module that holds the item, so
// `rusqlite::Connection` in `database::history::load` counts against
// `database::history`.
//
// What cargo-modules reads, from its source (`src/graph/builder.rs`, 0.28.0):
// a module's scope (its `use` imports and declarations) and the types of a
// function's parameters and return, a struct's fields and an enum's variants.
// It does not read a path inside a function body. A crate named only by a
// fully qualified path in a body is therefore invisible: `dbus` was missed
// this way in `priority/linux.rs`, so that module imports `Connection` and the
// check sees it. A crate used that way again would pass unseen; the map's
// entries are checked for use, and a new module is expected to import what it
// uses (the project's style). Code behind `#[cfg(test)]` is not read either,
// as the tests are not the library's edges. `libc` is not resolved at all by
// cargo-modules 0.28.0 on this workspace, even when a module imports it (its
// `jarvis-process` use left no edge), and `windows-sys` was not resolved in a
// Windows-target analysis either, so neither is in the map.
//
// Linux and Windows run this check in CI (`rust-linux` and `rust`); macOS is
// out of CI (ADR-0069, JAR-256), so an entry that names macOS is checked only
// when someone runs the script there.
//
// The other tools were read before writing this script, and none answered:
// - clippy's `disallowed_types` and `disallowed_methods` are configured by a
//   type or method path and apply to the whole crate, with no module
//   condition (Clippy's lint list, `disallowed_types`: « Checks for any
//   reference to the given types in the code »; `clippy.toml` also has no
//   per-module setting).
// - `cargo deny`'s `bans` check denies a crate for the whole dependency
//   graph, not a module (cargo-deny, « bans »: « deny (or allow) specific
//   crates »).
// - `archunit` 0.0.6 (2026-12-07) can restrict the external crates a file
//   depends on (`depend_on_external_modules`, its README), but its subject is
//   a file, not a module: the map would name file globs, and the module each
//   file holds would have to be kept in step by hand. It runs as a
//   `cargo test` in each package (a dev-dependency and a test file per crate),
//   and it reports an empty selector, not an allowed crate that no longer
//   appears in the file; the ticket asks for the latter (ADR-0041). Its
//   `#[path]` handling, which this workspace uses, was not checked further.
// - `cargo-layers` 0.1.0 (2026-11-12, 33 downloads) is the closest: its
//   `[package.metadata.layers] restrict` lists paths only some modules may
//   name. It was not taken: 0.1.0 of a three-week-old crate, one package's
//   library or its only binary (README, « What the check reads ») where this
//   workspace has packages with a library and a binary, rules only for
//   modules the crate root declares, no report for a rule that no longer
//   applies (ADR-0041 requires one), and it refuses a module declared with
//   `#[path]` (`Error::PathAttribute` in its `src/lib.rs`), which
//   `jarvis-voice`'s `priority` uses for its per-system file.
//
// The map is not every dependency: `serde`, `tokio` and the other vocabulary
// and format crates name no outside world and are free everywhere (AGENTS.md,
// « Edges hold the outside »). A crate that reaches outside (network, disk,
// database, sound, GPU, OS, window) is listed with the modules that own it;
// the first use of one anywhere else fails this check, in every package.

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import { MODULES_VERSION, graphGap, moduleTargets, versionGap } from "./check-module-cycles.mjs";

const NODE = /^\s*"([^"]+)"\s*\[label="([^"]*)"/;
const EXTERNAL = /label="external [^|]*\|([^"]+)"/;
const MODULE = /label="[^"]*\bmod\|/;
const CRATE = /label="crate\|/;
const USES = /^\s*"([^"]+)"\s*->\s*"([^"]+)"\s*\[label="uses"/;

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
    reason: "AGENTS.md, « Edges hold the outside »: `rusqlite` only under `database/`",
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
    module: "jarvis",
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
 * Uses that break the map today, each with its reason and the refactor ticket
 * that removes it. The check tolerates exactly the module it names and fails
 * once that use is gone, so the entry goes with the refactor (ADR-0041).
 * Listed on JAR-272 and in the pull request that adds this check.
 */
export const PENDING = [
  {
    pkg: "jarvis-storage",
    crate: "rusqlite",
    module: "jarvis_storage::error",
    reason: "JAR-282 (Refactor · jarvis-storage): `StorageError::Sqlite` wraps the adapter's error",
  },
  {
    pkg: "jarvis-storage",
    crate: "rusqlite_migration",
    module: "jarvis_storage::error",
    reason: "JAR-282 (Refactor · jarvis-storage): `StorageError::Migration` wraps the adapter's error",
  },
  {
    pkg: "jarvis-storage",
    crate: "keyring_core",
    module: "jarvis_storage::error",
    reason: "JAR-282 (Refactor · jarvis-storage): `StorageError::Secret` wraps the store's error",
  },
  {
    pkg: "jarvis-storage",
    crate: "tracing_subscriber",
    module: "jarvis_storage::error",
    reason: "JAR-282 (Refactor · jarvis-storage): `StorageError::Logger` wraps the subscriber's error",
  },
  {
    pkg: "jarvis-models",
    crate: "reqwest",
    module: "jarvis_models::error",
    reason: "JAR-281 (Refactor · jarvis-model, jarvis-models and jarvis-process): `ModelsError` wraps the HTTP client's error",
  },
];

/** Whether `module` is `owner` or a module under it. */
function within(module, owner) {
  return module === owner || module.startsWith(`${owner}::`);
}

/**
 * Whether `entry` allows a use in `module`: its module and the modules under
 * it, unless `exact` says the root file alone (the shell's `lib.rs` uses
 * `tauri` to build the application; its modules each have their own entry).
 */
function covered(module, entry) {
  return entry.exact === true ? module === entry.module : within(module, entry.module);
}

/**
 * The external-crate uses of one target's `dot` graph, as
 * `{ pkg, module, crate }`, one entry per module and crate. `pkg` is the
 * workspace package and `workspaceCrates` the other workspace crates, whose
 * items are not outside. An edge from an item counts against the nearest
 * module that holds it; the crate root counts as a module of its own.
 */
export function parseExternalUses(dot, pkg, workspaceCrates = []) {
  const external = new Set();
  const modules = new Set();
  for (const line of dot.split("\n")) {
    const node = NODE.exec(line);
    if (node === null) continue;
    if (EXTERNAL.test(line)) {
      external.add(node[1]);
    } else if (MODULE.test(line) || CRATE.test(line)) {
      modules.add(node[1]);
    }
  }

  const known = new Set(workspaceCrates);
  const uses = new Map();
  for (const line of dot.split("\n")) {
    const edge = USES.exec(line);
    if (edge === null) continue;
    const [from, to] = [edge[1], edge[2]];
    if (!external.has(to)) continue;
    const crate = to.split("::")[0];
    if (known.has(crate)) continue;
    let module = null;
    for (const candidate of modules) {
      if (within(from, candidate) && (module === null || candidate.length > module.length)) {
        module = candidate;
      }
    }
    if (module === null) continue;
    uses.set(`${module}\t${crate}`, { pkg, module, crate });
  }
  return [...uses.values()].sort((a, b) =>
    a.module.localeCompare(b.module) || a.crate.localeCompare(b.crate),
  );
}

/**
 * The uses of `uses` that no entry of `responsibilities` allows and no entry
 * of `pending` excuses, as messages. An allowed module covers the modules
 * under it; a use of a crate the package may not use at all is refused too.
 */
export function violations(uses, responsibilities = RESPONSIBILITIES, pending = PENDING) {
  const found = [];
  const mapped = new Set([...responsibilities, ...pending].map((entry) => entry.crate));
  for (const use of uses) {
    if (!mapped.has(use.crate)) continue;
    const matches = (entry) =>
      entry.pkg === use.pkg && entry.crate === use.crate && covered(use.module, entry);
    if (responsibilities.some(matches) || pending.some(matches)) continue;
    const owners = responsibilities
      .filter((entry) => entry.pkg === use.pkg && entry.crate === use.crate)
      .map((entry) => entry.module);
    if (owners.length > 0) {
      found.push(
        `${use.pkg}: ${use.module} uses ${use.crate}, which belongs to ${owners.join(", ")}: move the use there (AGENTS.md, « Edges hold the outside »)`,
      );
    } else {
      found.push(
        `${use.pkg}: ${use.module} uses ${use.crate}, which no module of this crate may use: add the module that owns it to RESPONSIBILITIES, or remove the use`,
      );
    }
  }
  return found;
}

/**
 * The name this check uses for the running system (`windows`, `linux`,
 * `macos`), from Node's `process.platform`. A responsibility that names the
 * systems it applies to is skipped elsewhere: `jarvis-shell`'s Windows
 * modules are absent from a Linux graph, and the Windows CI checks them there.
 */
export function nodePlatform(platform = process.platform) {
  if (platform === "win32" || platform === "windows") return "windows";
  if (platform === "darwin" || platform === "macos") return "macos";
  return "linux";
}

/**
 * The `responsibilities` and `pending` entries that do not apply here, as
 * messages: an unknown package, a module the package does not declare on this
 * system, or an entry no use matches. `platforms` on an entry limits it to
 * the systems where its module is built.
 */
export function staleEntries(
  uses,
  modulesByPkg,
  responsibilities = RESPONSIBILITIES,
  pending = PENDING,
  here = nodePlatform(),
) {
  const found = [];
  const check = (entry, says) => {
    if (entry.platforms !== undefined && !entry.platforms.includes(here)) return;
    const modules = modulesByPkg.get(entry.pkg);
    if (modules === undefined) {
      found.push(`${entry.pkg}: no workspace package has this name (${says} entry for ${entry.crate})`);
      return;
    }
    if (!modules.has(entry.module)) {
      found.push(
        `${entry.pkg}: no module ${entry.module} for the ${says} entry of ${entry.crate} on ${here}: fix or remove the entry`,
      );
      return;
    }
    const used = uses.some(
      (use) => use.pkg === entry.pkg && use.crate === entry.crate && covered(use.module, entry),
    );
    if (!used) {
      found.push(
        `${entry.pkg}: ${entry.module} is listed ${says} for ${entry.crate} but does not use it: remove the entry`,
      );
    }
  };
  for (const entry of responsibilities) check(entry, "in RESPONSIBILITIES");
  for (const entry of pending) check(entry, "in PENDING");
  return found;
}

/** The library and binary targets of the workspace, as cargo-modules selects them. */
function workspaceTargets() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], { encoding: "utf8" }),
  );
  return moduleTargets(metadata.packages);
}

function moduleGraph({ pkg, select }) {
  return execFileSync(
    "cargo",
    [
      "modules",
      "dependencies",
      ...select,
      "-p",
      pkg,
      "--all-features",
      "--no-owns",
      "--no-sysroot",
    ],
    { encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
  );
}

/** The modules a target declares, the crate root included. */
export function targetModules(dot) {
  const modules = new Set();
  for (const line of dot.split("\n")) {
    const node = NODE.exec(line);
    if (node === null) continue;
    if (MODULE.test(line) || CRATE.test(line)) modules.add(node[1]);
  }
  return modules;
}

/**
 * What is wrong with a target's `dot` graph when it declares no module at all:
 * `null` when it was read, else a message. A graph without modules would make
 * every entry look absent on this system and pass the check, so it fails
 * closed, as check-module-cycles.mjs does for an unreadable graph.
 */
export function modulesGap(dot) {
  if (targetModules(dot).size === 0) {
    return "cargo modules returned no module: check its version and options";
  }
  return null;
}

function main() {
  let failed = false;
  const version = execFileSync("cargo", ["modules", "--version"], { encoding: "utf8" });
  const wrongVersion = versionGap(version);
  if (wrongVersion !== null) {
    console.error(wrongVersion);
    process.exit(1);
  }
  const targets = workspaceTargets();
  // Every crate root of the workspace, the shell's library included, is
  // internal: only an item cargo-modules labels `external` is outside.
  const crates = [...new Set(targets.map((target) => target.root))];
  const uses = [];
  const modulesByPkg = new Map();
  for (const target of targets) {
    const dot = moduleGraph(target);
    const gap = graphGap(dot, target.root);
    if (gap !== null) {
      failed = true;
      console.error(`${target.name}: ${gap}`);
      continue;
    }
    const modules = modulesByPkg.get(target.pkg) ?? new Set();
    const empty = modulesGap(dot);
    if (empty !== null) {
      failed = true;
      console.error(`${target.name}: ${empty}`);
      continue;
    }
    for (const module of targetModules(dot)) modules.add(module);
    modulesByPkg.set(target.pkg, modules);
    uses.push(...parseExternalUses(dot, target.pkg, crates));
  }

  const found = [...violations(uses), ...staleEntries(uses, modulesByPkg)];
  for (const message of found) console.error(message);
  if (found.length > 0) failed = true;
  if (!failed) {
    const mapped = uses.filter((use) =>
      RESPONSIBILITIES.some((entry) => entry.crate === use.crate),
    );
    console.log(
      `${mapped.length} uses of an outside crate, ${RESPONSIBILITIES.length} responsibilities, ${PENDING.length} pending`,
    );
  }
  if (failed) {
    console.error(
      "Keep an outside crate in the module that owns it (AGENTS.md, « Edges hold the outside »).",
    );
    process.exit(1);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}
