# ADR-0227: Outlook is a shipped plugin with accounts linked through the core

- Status: Proposed
- Date: 2026-12-31
- Tickets: JAR-877, JAR-875
- Supersedes points 1, 2, 4, 5 and 7 of [ADR-0189](ADR-0189-outlook-over-microsoft-graph.md)

## Context

ADR-0189 put Outlook's Microsoft Graph client, sign-in and tools inside `jarvis-plugins`' `HttpConnector`, the host every plugin runs through. A failure of that code ran in the shared host instead of in a plugin, and the host, the protocol and the core carried Microsoft's names and catalogue entries.

JAR-875 gave plugins accounts declared in their manifests: the core signs in with OAuth 2.0 code and PKCE, keeps the long token in the system credential store and lends a short token at each call in `_meta["jarvis/accounts"]`.

## Decision

1. **`jarvis.outlook` is a shipped plugin** (`plugins/outlook/`), off by default: its MCP server `jarvis-outlook` offers the eight `outlook_*` tools and reads each call's account token from `_meta`. The plugin calls Microsoft Graph with HTTPS only and no redirect. The host, the protocol and the core hold no Microsoft connector or catalogue entry; a failure of the plugin leaves Jarvis and the other plugins running.
2. **The manifest declares the accounts.** `outlook` asks `offline_access`, `User.Read`, `Mail.ReadWrite` and `Mail.Send` on `/consumers`; `outlook_calendar` asks `offline_access`, `User.Read` and `Calendars.ReadWrite`. `outlook_work` and `outlook_work_calendar` ask the same on `/organizations` (point 3 of ADR-0189). The core signs in once on `http://localhost:<port>/callback`, listened on both loopbacks, as Microsoft Entra accepts any port of that name alone, keeps the refresh token under `plugin:jarvis.outlook:<account>/oauth`, and lends the short token per call; `offline_access` is honoured by the returned refresh token, which names no right of the short one. Unlinking clears the vault and the cache.
3. **The client id is filled when the plugin is bundled.** `${JARVIS_MICROSOFT_CLIENT_ID}` is a public client id, substituted into the manifest when the plugin is staged for the installer or packaged for the signed list. Without the secret, the plugin is left out of both.
4. **Nothing is migrated or erased.** An Outlook connection recorded before this change and its vault entries stay; the user links the mailbox and calendar once in Connexions, in « Fonctions ». No setting is lost.
5. **The tools keep their behaviour from ADR-0189.** The same eight tools, effects, approval cards, receipts and ids: sending and events are asked each time, an unconfirmed sending says it may have been sent, an unconfirmed change says it may have been made, ids come from a tool result only, and each mail or event gets a short `m…` or `e…` id.

## Consequences

- The protocol version is unchanged: the tools are a plugin's, and the accounts use the plugin accounts of JAR-875.
- The core no longer reads a user's Outlook address for the prompt through the Microsoft connector.
- A real Microsoft Entra sign-in and Microsoft Graph account remain unchecked by CI: the plugin's tests run against a fake Graph on the loopback.
