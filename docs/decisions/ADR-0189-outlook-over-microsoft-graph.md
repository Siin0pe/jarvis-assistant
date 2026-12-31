# ADR-0189: Outlook is a connector of Jarvis over Microsoft Graph, with no MCP server

- Status: Proposed, points 1, 2, 4, 5 and 7 superseded by [ADR-0227](ADR-0227-outlook-is-a-plugin.md)
- Date: 2026-12-29
- Tickets: JAR-476, JAR-775 (sending), JAR-776 (calendar)
- Replaces, in [ADR-0104](ADR-0104-connection-catalogue.md): « Outlook enters the catalogue with Softeria's server »
- Amends [ADR-0102](ADR-0102-connections.md) (« a connection is an MCP server ») and [ADR-0162](ADR-0162-mail-plugin-for-other-providers.md) (the mailbox a mail plugin stands in for)

## Context

Microsoft refuses passwords over IMAP and publishes no MCP server for a personal Outlook.com or Hotmail account. ADR-0104 chose Softeria's server, run locally over HTTP: Jarvis would ship Node 20 and a third-party program, and keep both up to date. `rmcp`'s authorization always sends `resource` (RFC 8707), which Entra is reported to refuse (third-party reports, not documented by Microsoft, to confirm at the first real sign-in).

## Decision

1. **A built-in connector.** A catalogue connection may be served in memory: `jarvis-plugins`' `connection/microsoft/` answers the `McpConnector` port with a session whose tools are Microsoft Graph requests, with no MCP server. A connection is Outlook's by its address: `https://graph.microsoft.com/v1.0/me/messages` for the mailbox and `https://graph.microsoft.com/v1.0/me/events` for the calendar, linked separately in the catalogue (« Outlook » and « Agenda Outlook »).
2. **The sign-in uses `oauth2`** without an HTTP client of its own: a public client with PKCE, no secret, Jarvis comparing `state` itself. The redirect is `http://localhost:<port>/callback`, listened on both `127.0.0.1` and `::1`.
3. **One account per kind of Microsoft account.** A personal one signs in and refreshes on `/consumers`, a work or school one (Microsoft 365, JAR-777) on `/organizations`: `common` would refuse a personal account's first refresh ([connections](../research/connections.md)). The plugin declares both, for the mailbox and for the calendar; with both linked, a call is refused rather than sent from an account the user did not name. An organization's consent that is missing is its administrator's to give, said as `admin_approval_needed`: Entra's default policy keeps `Mail.ReadWrite` and `Calendars.ReadWrite` for one ([consent policies](https://learn.microsoft.com/en-us/entra/identity/enterprise-apps/manage-app-consent-policies)).
4. **The credential store keeps the refresh token alone**, cut past 1,280 UTF-16 characters: pieces under a generation, then the header naming them, then the old pieces erased. The access token stays in memory. One lock per connection covers refreshing, signing in again and forgetting.
5. **The client is compiled into the official builds** (`JARVIS_MICROSOFT_CLIENT_ID`, [ADR-0121](ADR-0121-google-client-of-jarvis.md)). A build without it does not offer Outlook.
6. **Tools prefixed `outlook_`.** The mailbox offers four tools — find, read, write a draft, send (`Mail.ReadWrite`, `Mail.Send`) — and none moves or deletes. The calendar is linked separately with `Calendars.ReadWrite` and offers four tools — list, read, create, update (`outlook_list_events`, `outlook_get_event`, `outlook_create_event`, `outlook_update_event`) — with no deletion, so Google Agenda linked at the same time keeps working with no name collision. Both ask `offline_access` and `User.Read`, go through the permission gate as any connection's tool, return untrusted output, and require object ids (`messageId`, `eventId`) from a tool result only. Each mail or event gets a short id of the session (`m…` or `e…`) in place of Graph's, long and sometimes ended by « = », so that a later request keeps it ([ADR-0180](ADR-0180-earlier-ids-to-read-again.md)).
   Graph mails the guests itself, so creating or changing an event is asked each time (`online_irreversible`, [ADR-0122](ADR-0122-mail-sent-after-a-card.md)); a change never touches the guest list, and the card names the event. The model reads and writes the user's local time, converted by the connector.
7. While a mail plugin serves, an Outlook mailbox never linked is not proposed, as Gmail.
8. **Sending is Gmail's** ([ADR-0122](ADR-0122-mail-sent-after-a-card.md)): `outlook_send_message` (Graph's `sendMail`) is asked on the card each time, which shows every recipient, the subject and the whole text. A sending Graph does not confirm (no answer within 27 s, a server error, a connection closed meanwhile) is said « may have been sent », never « not sent ».
9. **A sign-in kept without `Mail.Send` is not used**: the header of the kept token records the right, a header without it asks for a sign-in, and the « Lier » card signs in once more.

## Consequences

- `PROTOCOL_VERSION` is 95 (93 for the mailbox, 95 with `OutlookCalendar`).
- Jarvis ships no Node and no third-party server, and writes and keeps the Outlook tools itself.
- An account linked before sending signs in again, once.
- After a sending that was not confirmed, the receipt does not say the mail was sent. The core does not read the answer for such a claim, as for Gmail and the mail plugin.
- Microsoft 365 is untried with a real organization.
- A real sign-in waits for the maintainers to register the application in Microsoft Entra. Until then the connector is proved against a fake Microsoft only: the refusal of `resource`, what `/me` gives as `userPrincipalName` for a personal account and consent without publisher verification are unchecked.
- An application registered with a personal Microsoft account cannot be publisher-verified later: verifying would take a new registration, so a new client id.
