// The exceptions of check-os-less.mjs, each with its reason (AGENTS.md,
// « Checks are never bypassed »; ADR-0041): a new entry needs the human's
// agreement and names it, and an entry that no longer matches a system cfg
// fails the check.
//
// `ALLOWED` holds a file where a system `cfg` is legitimate outside a
// per-system file. `PENDING` holds a gap the audit of JAR-290 found, owned by
// a refactor ticket: the entry goes with the ticket's fix.

/**
 * Files where a system `cfg` is legitimate outside a per-system file, each
 * with its reason.
 */
export const ALLOWED = [
  {
    path: "crates/jarvis-shell/src-tauri/src/shortcuts/system.rs",
    reason:
      "the module that is itself the per-system switch: it re-exports the Linux backend and gives the other systems the no-op (ADR-0014)",
  },
  {
    path: "plugins/office/src/main.rs",
    reason:
      "the crate root silences dead_code where only the Windows implementations drive an application: a lint expectation, not OS-specific behaviour, and it fails on its own when the code is no longer dead (ADR-0041)",
  },
];

/**
 * Gaps the audit of JAR-290 found, each owned by a refactor ticket: a system
 * `cfg` still sits in a module that is not per-system. The entry goes with
 * the ticket's fix, and this check fails while it stays without a match.
 */
export const PENDING = [
  {
    path: "plugins/files/src/path.rs",
    reason:
      "cfg!(windows) in name(): move the name rule behind a per-system module (JAR-285)",
  },
  {
    path: "plugins/files/src/change.rs",
    reason:
      "two temporary() variants: move the rights of a new file to a per-system module (JAR-285)",
  },
  {
    path: "plugins/screen/src/frame.rs",
    reason:
      "CaptureError variants and new() gated by cfg: move them to the capture's per-system modules (JAR-285)",
  },
  {
    path: "plugins/office/src/error.rs",
    reason:
      "error variants one system alone can produce: move them to the per-system error module (JAR-285)",
  },
  {
    path: "plugins/writing/src/selection/text.rs",
    reason:
      "checked() exists only for Windows and the tests: move it to the Windows selection module (JAR-285)",
  },
  {
    path: "crates/jarvis-storage/src/secrets.rs",
    reason:
      "three system_store() in one module: move each to a per-system file (JAR-282)",
  },
  {
    path: "crates/jarvis-models/src/space.rs",
    reason:
      "cfg!(windows) in the free-space resolution: move the path rules to a per-system module (JAR-281)",
  },
  {
    path: "crates/jarvis-process/src/lib.rs",
    reason:
      "the child's group state and its kill/drop gated in the root module: move them to unix.rs / linux.rs / windows.rs (JAR-281)",
  },
  {
    path: "crates/jarvis-shell/src-tauri/src/autostart.rs",
    reason:
      "the AppImage value chosen by cfg: move the choice to the per-system login item (JAR-283)",
  },
  {
    path: "crates/jarvis-shell/src-tauri/src/hud_windows.rs",
    reason:
      "set_page_visible gated by cfg: move the Windows call and the no-op to per-system modules (JAR-283)",
  },
  {
    path: "crates/jarvis-shell/src-tauri/src/launch.rs",
    reason:
      "two hand_over() variants: move each to a per-system module (JAR-283)",
  },
  {
    path: "crates/jarvis-shell/src-tauri/src/lib.rs",
    reason:
      "the macOS full screen cfg: move it to hud_windows' macOS module (JAR-283)",
  },
  {
    path: "crates/jarvis-shell/src-tauri/src/start_failure.rs",
    reason:
      "two show_start_failure() variants: move the Windows message box and the no-op to per-system modules (JAR-283)",
  },
  {
    path: "crates/jarvis-cli/src/transport.rs",
    reason:
      "the connect() wrapper and its cfg per system: move each into the windows/unix module it already declares (JAR-286)",
  },
];
