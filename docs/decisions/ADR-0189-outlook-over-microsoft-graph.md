# ADR-0189: Outlook is a connector of Jarvis over Microsoft Graph, with no MCP server

- Status: Proposed
- Date: 2026-12-29
- Ticket: JAR-476, JAR-775 (sending)
- Replaces, in [ADR-0104](ADR-0104-connection-catalogue.md): « Outlook enters the catalogue with Softeria's server »
- Amends [ADR-0102](ADR-0102-connections.md) (« a connection is an MCP server ») and [ADR-0162](ADR-0162-mail-plugin-for-other-providers.md) (the mailbox a mail plugin stands in for)

## Context

Microsoft refuses passwords over IMAP and publishes no MCP server for a personal Outlook.com or Hotmail account. ADR-0104 chose Softeria's server, run locally over HTTP: Jarvis would ship Node 20 and a third-party program, and keep both up to date. `rmcp`'s authorization always sends `resource` (RFC 8707), which Entra is reported to refuse (third-party reports, not documented by Microsoft, to confirm at the first real sign-in).

## Decision

1. **A built-in connector.** A catalogue connection may be served in memory: `jarvis-plugins`' `connection/microsoft/` answers the `McpConnector` port with a session whose tools are Microsoft Graph requests, with no MCP server. A connection is Outlook's by its address, `https://graph.microsoft.com/v1.0/me/messages`.
2. **The sign-in uses `oauth2`** without an HTTP client of its own: a public client with PKCE, no secret, Jarvis comparing `state` itself. The redirect is `http://localhost:<port>/callback`, listened on both `127.0.0.1` and `::1`.
3. **Personal accounts first, on `/consumers`.** Microsoft 365 is a separate task.
4. **The credential store keeps the refresh token alone**, cut past 1,280 UTF-16 characters: pieces under a generation, then the header naming them, then the old pieces erased. The access token stays in memory. One lock per connection covers refreshing, signing in again and forgetting.
5. **The client is compiled into the official builds** (`JARVIS_MICROSOFT_CLIENT_ID`, [ADR-0121](ADR-0121-google-client-of-jarvis.md)). A build without it does not offer Outlook.
6. **Four tools, prefixed `outlook_`**: find, read, write a draft, send. None moves or deletes. The rights asked are `offline_access`, `User.Read`, `Mail.ReadWrite` and `Mail.Send`. They go through the permission gate as any connection's tool, their output untrusted, the ids from a tool result only. A mail's id is a short one the session maps to Graph's, long and sometimes ended by « = », so that a later request keeps it ([ADR-0180](ADR-0180-earlier-ids-to-read-again.md)).
7. While a mail plugin serves, an Outlook mailbox never linked is not proposed, as Gmail.
8. **Sending is Gmail's** ([ADR-0122](ADR-0122-mail-sent-after-a-card.md)): `outlook_send_message` (Graph's `sendMail`) is asked on the card each time, which shows every recipient, the subject and the whole text. A sending Graph does not confirm (no answer within 27 s, a server error, a connection closed meanwhile) is said « may have been sent », never « not sent ».
9. **A sign-in kept without `Mail.Send` is not used**: the header of the kept token records the right, a header without it asks for a sign-in, and the « Lier » card signs in once more.

## Consequences

- `PROTOCOL_VERSION` is 93.
- Jarvis ships no Node and no third-party server, and writes and keeps the Outlook tools itself.
- An account linked before sending signs in again, once.
- The calendar is a later task.
- After a sending that was not confirmed, the core's check of « envoyé » against what ran (`agent/run/mail.rs`) still corrects a claim as not sent, as for Gmail and the mail plugin.
- A real sign-in waits for the maintainers to register the application in Microsoft Entra. Until then the connector is proved against a fake Microsoft only: the refusal of `resource`, what `/me` gives as `userPrincipalName` for a personal account and consent without publisher verification are unchecked.
- An application registered with a personal Microsoft account cannot be publisher-verified later: verifying would take a new registration, so a new client id.
