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
    name: "gmail",
    reason: "current occurrences, until the provider moves to its plugin",
    files: {
      "crates/jarvis-core/src/account_tool.rs": 5,
      "crates/jarvis-core/src/agent/given.rs": 1,
      "crates/jarvis-core/src/agent/prompt.rs": 1,
      "crates/jarvis-core/src/connections/policy.rs": 5,
      "crates/jarvis-core/src/connections/words.rs": 77,
      "crates/jarvis-core/src/connections_tool.rs": 2,
      "crates/jarvis-core/src/mail_plugin.rs": 3,
      "crates/jarvis-core/src/messages.rs": 88,
      "crates/jarvis-core/src/permissions/connections_card.rs": 3,
      "crates/jarvis-core/src/permissions/sending_card.rs": 2,
      "crates/jarvis-protocol/src/connection.rs": 1,
      "crates/jarvis-protocol/src/connection/catalogue.rs": 3,
      "crates/jarvis-protocol/src/connection/gmail.rs": 1,
      "crates/jarvis-protocol/src/plugin/core.rs": 1,
      "crates/jarvis-shell/src/lib/settings/connect/ServiceIcon.svelte": 1,
      "crates/jarvis-shell/src/lib/texts/connections.ts": 4,
      "crates/jarvis-shell/src/lib/texts/conversation.ts": 2,
      "crates/jarvis-shell/src/lib/texts/conversation/texts/en.ftl": 1,
      "crates/jarvis-shell/src/lib/texts/conversation/texts/fr.ftl": 1,
      "crates/jarvis-shell/src/lib/texts/functions/texts/en.ftl": 4,
      "crates/jarvis-shell/src/lib/texts/functions/texts/fr.ftl": 4,
    },
  },
  {
    name: "google",
    reason: "current occurrences, until the provider moves to its plugin",
    files: {
      "crates/jarvis-core/src/account_tool.rs": 22,
      "crates/jarvis-core/src/agent/given.rs": 1,
      "crates/jarvis-core/src/connections/policy.rs": 1,
      "crates/jarvis-core/src/connections/search.rs": 2,
      "crates/jarvis-core/src/connections/words.rs": 18,
      "crates/jarvis-core/src/messages.rs": 2,
      "crates/jarvis-core/src/permissions.rs": 1,
      "crates/jarvis-core/src/permissions/connections_card.rs": 5,
      "crates/jarvis-core/src/permissions/review.rs": 1,
      "crates/jarvis-core/src/upcoming/ports.rs": 1,
      "crates/jarvis-core/src/upcoming/watch.rs": 1,
      "crates/jarvis-protocol/src/connection/agenda.rs": 3,
      "crates/jarvis-protocol/src/connection/catalogue.rs": 25,
      "crates/jarvis-protocol/src/connection/docs.rs": 2,
      "crates/jarvis-protocol/src/connection/gmail.rs": 3,
      "crates/jarvis-protocol/src/connection/known.rs": 1,
      "crates/jarvis-protocol/src/connection/record.rs": 2,
      "crates/jarvis-protocol/src/connection/sheets.rs": 2,
      "crates/jarvis-protocol/src/connection/slides.rs": 2,
      "crates/jarvis-protocol/src/mcp.rs": 2,
      "crates/jarvis-protocol/src/plugin/core.rs": 1,
      "crates/jarvis-shell/src/lib/design/fonts.ts": 2,
      "crates/jarvis-shell/src/lib/settings/connect/ServiceIcon.svelte": 5,
      "crates/jarvis-shell/src/lib/texts/connections.ts": 20,
      "crates/jarvis-shell/src/lib/texts/conversation.ts": 10,
      "crates/jarvis-shell/src/lib/texts/conversation/texts/en.ftl": 5,
      "crates/jarvis-shell/src/lib/texts/conversation/texts/fr.ftl": 5,
      "crates/jarvis-shell/src/lib/texts/functions/texts/en.ftl": 13,
      "crates/jarvis-shell/src/lib/texts/functions/texts/fr.ftl": 13,
    },
  },
  {
    name: "hotmail",
    reason: "current occurrences, until the provider moves to its plugin",
    files: {
      "crates/jarvis-protocol/src/connection/catalogue.rs": 2,
      "crates/jarvis-shell/src/lib/texts/functions/texts/en.ftl": 2,
      "crates/jarvis-shell/src/lib/texts/functions/texts/fr.ftl": 2,
    },
  },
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
      "crates/jarvis-shell/src/lib/popups/office/changes.ts": 1,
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
  {
    name: "microsoft",
    reason: "current occurrences, until the provider moves to its plugin",
    files: {
      "crates/jarvis-core/src/permissions/sending_card.rs": 1,
      "crates/jarvis-protocol/src/connection/catalogue.rs": 2,
      "crates/jarvis-protocol/src/connection/outlook.rs": 3,
      "crates/jarvis-shell/src/lib/settings/connect/programs.ts": 1,
    },
  },
  {
    name: "open-meteo",
    reason: "current occurrences, until the provider moves to its plugin",
    files: {
      "crates/jarvis-shell/src/lib/fullscreen/edges/Weather.svelte": 1,
      "crates/jarvis-shell/src/lib/texts/chrome/texts/en.ftl": 1,
      "crates/jarvis-shell/src/lib/texts/chrome/texts/fr.ftl": 1,
    },
  },
  {
    name: "outlook",
    reason: "current occurrences, until the provider moves to its plugin",
    files: {
      "crates/jarvis-core/src/account_tool.rs": 10,
      "crates/jarvis-core/src/agent/given.rs": 1,
      "crates/jarvis-core/src/connections/policy.rs": 8,
      "crates/jarvis-core/src/connections/words.rs": 27,
      "crates/jarvis-core/src/mail_plugin.rs": 1,
      "crates/jarvis-core/src/messages.rs": 18,
      "crates/jarvis-core/src/permissions/connections_card.rs": 6,
      "crates/jarvis-core/src/permissions/sending_card.rs": 3,
      "crates/jarvis-protocol/src/connection.rs": 1,
      "crates/jarvis-protocol/src/connection/catalogue.rs": 4,
      "crates/jarvis-protocol/src/connection/outlook.rs": 11,
      "crates/jarvis-shell/src/lib/settings/connect/ServiceIcon.svelte": 2,
      "crates/jarvis-shell/src/lib/texts/connections.ts": 8,
      "crates/jarvis-shell/src/lib/texts/conversation.ts": 4,
      "crates/jarvis-shell/src/lib/texts/conversation/texts/en.ftl": 2,
      "crates/jarvis-shell/src/lib/texts/conversation/texts/fr.ftl": 2,
      "crates/jarvis-shell/src/lib/texts/functions/texts/en.ftl": 6,
      "crates/jarvis-shell/src/lib/texts/functions/texts/fr.ftl": 6,
    },
  },
];
