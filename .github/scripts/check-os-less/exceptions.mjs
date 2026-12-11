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
export const PENDING = [];
