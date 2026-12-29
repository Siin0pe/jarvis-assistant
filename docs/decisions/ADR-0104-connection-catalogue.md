# ADR-0104: The catalogue offers Google Agenda, then Gmail, on their endpoints without elicitation, with a client the user creates

- Status: Proposed; « The catalogue lives in the core » (point 1) superseded by [ADR-0187](ADR-0187-known-services-in-the-adapter.md), Outlook replaced by [ADR-0189](ADR-0189-outlook-over-microsoft-graph.md)
- Date: 2026-12-14
- Ticket: JAR-394

## Context

A connection is an MCP server online that the user adds by its address ([ADR-0102](ADR-0102-connections.md)). Few users know a server's address, its publisher, or what its tools can do to their account. The catalogue lists the servers Jarvis has read, so the user picks one by name. Each entry says what the server can read and what it can change.

Google publishes MCP servers for Google Calendar and Gmail, generally available since 2026-11-24. Each has two endpoints. `/mcp/v1` holds every tool, including those that ask the client for a form elicitation on every call (a mail sent, an event deleted). `/mcp/v1self` leaves those tools out. Google's authorization server registers no client on its own: there is no Dynamic Client Registration and no Client ID Metadata Document. Reading Gmail is a restricted scope. A single Google project serving every user needs Google's restricted scope verification and a security assessment every year, and its quota of 5,000 requests a day per product is shared by everyone. A project in Personal mode needs no verification, and its quota is its owner's. Microsoft publishes no MCP server for a personal Outlook account. The sources are in [research/connections.md](../research/connections.md).

## Decision

- **The catalogue lives in the core.** `connections::catalogue` writes each server once, in the order it is offered: Google Agenda, then Gmail. `connection.catalogue` answers `connection_catalogue { entries }`. An entry is a `CatalogueEntry { id, name, publisher, url, reads, changes, signIn }` (`jarvis-protocol`'s `connection`). Its name, publisher and address are the types `connection.add` takes, so adding an entry is `connection.add` with its values.
- **What an entry can do is typed.** `reads` lists `ConnectionReading` values: events, calendars, free time, mail, drafts, labels, filters. `changes` lists `ConnectionChange` values: create events, update events, answer invitations, write drafts, label mail, create filters, mark spam, trash mail. They come from the tools the entry's endpoint lists, as its publisher documents them. Every change still goes through the permission gate as any tool of a connection does (ADR-0102).
- *Replaced by [ADR-0122](ADR-0122-mail-sent-after-a-card.md): `/mcp/v1`, with Jarvis's card.* **A Google entry uses `/mcp/v1self`.** Jarvis answers no form elicitation. The tools that would ask for one are absent from that endpoint, so none fails on every call. As a result, Gmail in the catalogue writes drafts but never sends a mail, and Agenda changes events but never deletes one.
- *Replaced by [ADR-0121](ADR-0121-google-client-of-jarvis.md): Jarvis has its own Google client.* **A Google entry signs in with the user's client** (`CatalogueSignIn::ClientOfTheUser`). The user creates a Google Cloud project in Personal mode and a Desktop client, then gives Jarvis the client's id and secret. Jarvis keeps the secret in the system credential store. The user creates the project and the keys; Jarvis and its agents never do. The steps are in [research/connections.md](../research/connections.md#what-the-user-does-to-use-google-agenda-and-gmail). Jarvis has no Google project of its own, so there is no verification to ask for and no quota shared between users.
- **Outlook enters the catalogue with Softeria's server** (`@softeria/ms-365-mcp-server`, MIT). Its code and license read, it is chosen; it enters once Jarvis starts a local MCP server for a connection. It runs with Node 20 or later, a pinned version, Jarvis's own Azure app and `--http 127.0.0.1:<port>`.

## Consequences

- `PROTOCOL_VERSION` is 47.
- For a Google entry to connect, the connection needs the user's client: its id recorded with the connection, its secret in the credential store, and the sign-in started without waiting for a 401, since Google answers an `initialize` without a token. It also asks for offline access and accepts Google's issuer with or without its trailing slash.
- The « Fonctions » page shows the catalogue, with what each entry reads and changes, in the user's words.

## Not decided here

- Whether the HUD shows `/mcp/v1`'s tools that ask for an elicitation once Jarvis answers elicitations.
