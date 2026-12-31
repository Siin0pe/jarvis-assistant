// The provider names and the current exceptions of `../check-core-names.mjs`.
// A leaf on purpose: the check's functions take these lists as parameters
// with these as defaults, so a test can judge other names and exceptions.

/**
 * Provider names refused in the core, the protocol and the HUD: the services
 * Jarvis connects to (Google, its products, Microsoft and Outlook), the
 * weather provider and the web search engine.
 */
export const PROVIDERS = [
  "google",
  "gmail",
  "googleapis",
  "googlemail",
  "googleusercontent",
  "outlook",
  "hotmail",
  "microsoft",
  "microsoftonline",
  "open-meteo",
  "duckduckgo",
];

/**
 * The occurrences of a provider name or a plugin identifier that already
 * exist, each with its exact count: an entry shrinks as occurrences leave,
 * and one that no longer matches fails the check. None may be added.
 */
export const EXCEPTIONS = [
  {
    name: "jarvis.files",
    reason: "current occurrences, until the plugin identifier leaves the core, the protocol and the HUD",
    files: {
      "crates/jarvis-protocol/src/ids.rs": 1,
    },
  },
  {
    name: "jarvis.office",
    reason: "current occurrences, until the plugin identifier leaves the core, the protocol and the HUD",
    files: {
      "crates/jarvis-protocol/src/plugin/manifest.rs": 1,
    },
  },
  {
    name: "jarvis.reminders",
    reason: "current occurrences, until the plugin identifier leaves the core, the protocol and the HUD",
    files: {
      "crates/jarvis-protocol/src/notice.rs": 1,
      "crates/jarvis-protocol/src/plugin/core.rs": 1,
      "crates/jarvis-protocol/src/plugin/validate.rs": 1,
      "crates/jarvis-protocol/src/turn.rs": 1,
    },
  },
];
