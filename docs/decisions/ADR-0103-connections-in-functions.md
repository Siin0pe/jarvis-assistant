# ADR-0103: The connections in « Fonctions », added from a window that reads the server first, their tools asking by default

- Status: Proposed
- Date: 2026-12-14
- Ticket: JAR-393
- Completes: [ADR-0102](ADR-0102-connections.md), whose commands and events this page drives.

## Context

A connection (ADR-0102) is added, connected, signed out and removed by commands, and its state follows by events. The user needs one place to do it, the place where the plugins' tools are already set (« Fonctions », ADR-0084), and needs to see what a server is before Jarvis records it and opens a sign-in page.

The core trusts nothing a connection's server says of its tools (ADR-0102, « Tools »): none is read-only. A tool with no reason to confirm runs at « Toujours » by default (ADR-0084), so a connection's tools would act on the user's account online, sending a mail or creating an event, without a card until the user set them.

## Decision

- **One list.** « Fonctions » lists the connections of `connection.list` after the plugins, each tagged « Connexion », with its state. The HUD's store keeps each connection's last `connection.state` (`HudState.connections`), `null` once `connection.removed` arrived, so the page follows a connection the model or another window changed. A connected connection counts as on, for the count and the filter.
- **A connection's page.** It shows the name, the publisher, the address and the state, and offers what the state allows: « Se connecter », « Réessayer » after a failure, « Annuler » while the sign-in page is open or the server is being reached (`connection.disconnect`), « Se reconnecter » (`connection.disconnect`, then `connection.connect`: a new sign-in, another account possible) and « Se déconnecter » once connected, and « Retirer », which asks first. Connected, its tools are set « Toujours », « Demander » or « Jamais » as a plugin's, with the same `permission.update`.
- **The window that adds one.** « Ajouter une connexion » opens a modal window. The address typed is sent only when the core can read it as a `ConnectionUrl` (https, or http on the loopback, no credentials, no fragment); `connection.inspect` then shows who signs the user in (the authorization server's host, or no sign-in) and the rights asked, before anything is recorded. A server Jarvis cannot register with stops there. A name (the server's host by default, at most 80 characters) and an optional publisher go with `connection.add`, followed by `connection.connect`; the window then follows the connection's state: the sign-in in the browser, connected with its number of tools, refused, expired, with « Réessayer ».
- **A connection's tool asks by default.** `PermissionReason::OnlineService` is the reason of every tool of a connection: the gate asks it by default, and the user may set it to « Toujours » or « Jamais » like any other. `ConnectionTool` carries that reason (`confirm`), so the page shows the default the gate holds instead of a copy of the core's rule.
- The catalogue of known servers (Google Agenda, Gmail, Outlook) adds its entries to this window; it is not decided here.

## Consequences

- `PROTOCOL_VERSION` is 47.
- The account a connection is signed in to is not shown: the protocol carries no account, and reading one asks the OpenID `id_token` Jarvis does not keep (ADR-0102, « The tokens »).

## Sources

- MCP specification 2025-11-25, « Authorization »: https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization
- RFC 9728, OAuth 2.0 Protected Resource Metadata: https://www.rfc-editor.org/rfc/rfc9728
