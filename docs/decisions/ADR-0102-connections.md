# ADR-0102: A connection is an MCP server online, signed in to in the browser, its tools beside the plugins'

- Status: Proposed, `connection.remove` amended by [ADR-0177](ADR-0177-forget-rules-of-a-removed-connection.md)
- Date: 2026-12-13
- Ticket: JAR-392

## Context

A user's agenda and mail live online (Google Agenda, Gmail, Outlook), and their publishers offer MCP servers over Streamable HTTP, behind the authorization of the MCP specification (2025-11-25, « Authorization »: OAuth 2.1 with PKCE, protected resource metadata, RFC 9728, and authorization server metadata, RFC 8414). The built-in plugins are local MCP servers over stdio (ADR-0004); a server online is reached by an address, holds the user's account, and returns text Jarvis did not write.

The settings' « Fonctions » page lists the plugins; a connection sits there beside them, tagged « Connexion », and each of its tools is set « toujours », « demander » or « jamais » as a plugin's is (ADR-0084).

## Decision

- **A connection is user data.** `Connection { id, name, url, publisher }` (`jarvis-protocol`'s `connection`), recorded under `[connections."<id>"]` of `config.toml` and read with `deny_unknown_fields`. Its name and publisher are `ConnectionText` (trimmed, 1 to 80 characters, one line); its address is `ConnectionUrl`: `https`, or `http` only on the loopback (the MCP specification's « Communication Security »), no user or password, no fragment, 2,048 bytes at most. Its id is drawn by the core (UUID v7).
- **Commands and events.** `connection.list` (`connections`), `connection.inspect { url }` (`connection_metadata`: whether the server asks a sign-in, its issuer, scopes and how Jarvis would register), `connection.add { name, url, publisher? }` (`connection`, disconnected; an address already recorded is `connection_exists`), `connection.connect`, `connection.disconnect` and `connection.remove { connectionId }` (`accepted`). `connection.state { connectionId, state }` follows every change: `disconnected`, `authorizing` (the sign-in page is open), `connecting`, `connected { tools }`, `failed { failure }`; `connection.removed { connectionId }` follows a removal. A failure is a code (`unreachable`, `not_mcp`, `authorization_refused`, `authorization_timed_out`, `authorization_unsupported`, `browser_unavailable`, `vault_unavailable`, `tool_taken`, `timed_out`, `lost`); its detail goes to the log only.
- **Ports.** The core's `ConnectionHost` holds the rules and the states; it reaches the servers through `McpConnector` (inspect, connect, authorize, forget), records through `ConnectionStore`, and gives a connected server's tools to the engine through `ServerHost`, which the agent loop implements. `jarvis-plugins`' `HttpConnector` implements `McpConnector` with `rmcp`'s Streamable HTTP client and authorization (`transport-streamable-http-client-reqwest`, `auth`); `jarvis-storage`'s `ConfigStore` implements `ConnectionStore` and `ConnectionVault`.
- **The sign-in.** `connection.connect` connects without a token first; a server that answers 401 asks a sign-in (`authorizing`). Jarvis binds `127.0.0.1` on a port the system chooses, path `/callback` (RFC 8252 §7.3), opens the authorization page in the default browser (`open`), and waits for the redirect 10 minutes at most (RFC 6749 §4.1.2's longest code lifetime). The request carries PKCE S256 and the resource (RFC 8707), both through `rmcp`. Jarvis registers with its Client ID Metadata Document when the authorization server says it supports one (`client_id_metadata_document_supported`), else by Dynamic Client Registration (RFC 7591) as a native application named « Jarvis ». The redirect's `error` names an RFC 6749 code only, never the server's text. The page answers the browser in the user's language, then the port closes.
- **The tokens.** They go to the system credential store under `mcp:<id>/oauth` (`ConnectionVault`), as JSON, without the OpenID `id_token` Jarvis never reads; never to a file or a log. `rmcp` refreshes an expired access token with the refresh token; a refused refresh asks a sign-in again. `connection.disconnect` and `connection.remove` forget them.
- **Tools.** A connected server's tools are owned by `mcp:<id>` (`ConnectionId::owner`), which no plugin id can be (a plugin's id is a slug), and reviewed by the same permission gate. Its annotations come from a server Jarvis does not control, so none is trusted: every tool is a change (`read_only = false`), announced and validated as its permission in « Fonctions » and the rules say, and its result is untrusted (ADR-0030). A tool whose name another plugin or connection already has refuses the connection (`tool_taken`): a call and a rule name their tool. A narrow background read declared by the session (`McpSession::next_event_request`, Google Agenda's `list_events`) may run outside a turn only when the user set that whole tool to « Toujours » (`PlanGate::unasked`), never opening a card and never answering an approval prompt ([ADR-0151](ADR-0151-upcoming-item-pushed-by-plugins.md)).
- **At start.** Every recorded connection connects on its own task, without a browser: a server that asks a sign-in leaves it `disconnected` until the user connects it. Reaching a server and listing its tools take 30 s at most (`CONNECT_TIMEOUT`, a plugin server's start). A server that closes the connection is `failed { lost }` and its tools are removed; the user connects it again.

## Consequences

- `PROTOCOL_VERSION` is 46.
- `jarvis-plugins` reaches the network (`reqwest` in `connection`) and the browser (`open` in `connection::browser`), both in the crate responsibilities' map.
- The HUD's « Fonctions » page builds on these commands and events; the catalogue of known servers and the model proposing a connection build on `connection.inspect` and `connection.add`.

## Not decided here

- Where Jarvis's Client ID Metadata Document is served: `CLIENT_METADATA_URL` names `docs/oauth/client-metadata.json` of the repository on GitHub, an HTTPS address that serves the file as text. A server that needs a client registered in advance (Google's) needs its client id given to Jarvis.
