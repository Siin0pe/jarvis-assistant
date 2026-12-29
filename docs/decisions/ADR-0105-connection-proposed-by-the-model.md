# ADR-0105: The model proposes a connection, which the user adds with a click on a card

- Status: Proposed; point 7 replaced by [ADR-0140](ADR-0140-mcp-server-search.md) and [ADR-0178](ADR-0178-found-server-card-and-resume.md); point 2 kept by [ADR-0181](ADR-0181-local-mcp-server-over-stdio.md)
- Date: 2026-12-14
- Ticket: JAR-395

## Context

A connection is an MCP server online that reaches the user's account ([ADR-0102](ADR-0102-connections.md)). To « connecte mon Gmail », or to an address the user reads out, the model needs a way to set one up. Adding one gives Jarvis a new source of tools and of text from outside (ADR-0030), so the model never widens its own rights alone: as for a plugin the user left off ([ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md)), the user decides on a card. A spoken « oui » answers a card the user may not have read, and the card of a step that follows text from outside already takes only « non » by voice.

## Decision

1. **`connections.add { url }` is a core tool** (`CoreToolName::ConnectionsAdd`, `connections_tool.rs`), offered once the connection host answers it (`ConnectionLink`, bound by `ConnectionHost::answer_tool`). Its arguments are read with `deny_unknown_fields`: the address is a `ConnectionUrl` (`https`, or `http` on the loopback only), and the connection is named after its host. The schema leaves `additionalProperties` out, as the definition is sent with every request; the parser refuses any other argument. The model claims no publisher and names no permission.
2. **A program to run on the computer is never added by the model.** No `ConnectionUrl` names one, and the core has no other way to add a connection for the model.
3. **The card.** The gate asks every `connections.add` on a card whatever the tool's permission (`permissions/connections_card.rs`, `PermissionReason::SensitiveSetting`), with no « toujours » (`AlwaysOffer::Never`, no rule added). It reads « Ajouter la connexion mcp.example.com. Elle pourra lire et modifier ce à quoi ton compte lui donne accès. », the host taken from the address, which cannot claim another; the address is the card's value. Every tool of a connection is a change whose result is untrusted (ADR-0102): the card says what that covers, while the server is not yet reached.
4. **Only a click adds it.** A card that holds a `connections.add` takes only « non » by voice, as a card that names untrusted sources (`OpenCards::decide_spoken` answers `OnScreenOnly`).
5. **Then the host adds and connects it.** The call runs only when it comes back asked and allowed (`Decision::Ask`); the host records the connection, disconnected, then connects it, the sign-in page opening in the browser when its server asks one. An address already added is refused with a reason the model reads. Its tools come with the next request once it is connected.
6. **The model never changes a permission.** The user sets each tool of a connection in « Fonctions » ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)); `settings.set` never reaches the permissions.

7. **The address comes from the user** (JAR-489). A `connections.add` whose host is in none of the user's messages is not run and shows no card (`agent/given.rs`). In a real conversation the model made up a host to « send a mail », and a name nobody owns today may be bought tomorrow. A tool's result does not count: it may repeat the model's own words or hold text from outside. The user can always type an address in « Fonctions ».

8. **A person's address is never made up** (JAR-489). A call to a connection with an argument that is an e-mail address (a recipient, a guest) runs only when the user gave the address, typed or said aloud (« paul arobase example point com »), or when the system prompt or a tool's result of the request holds it (`agent/given/people.rs`). In a real conversation the model filled in `test@example.com`. Here a tool's result counts, since an answer to a mail takes its address from the mail; the card still names the recipient.

## Consequences

- To « ajoute le serveur MCP https://mcp.example.com/mcp », the user sees a card, clicks « Oui », signs in if the server asks, then asks again.
- The tool's definition is sent with every request once the host answers it, about 63 tokens; with the longest prompt the core writes, the system prompt holds about 2,055 tokens, within its 2,500 (`docs/rules/numbers.md`). The definition is not yet measured on the tools bench against Qwen3.5-9B without thinking (`crates/jarvis-core/AGENTS.md`).
- A catalogue entry proposed by the model (« connecte mon Gmail ») can build on this tool: the catalogue ([ADR-0104](ADR-0104-connection-catalogue.md)) gives the address, the name and a publisher Jarvis trusts.

## Not decided here

- A local server (a program over stdio) typed by the user in « Fonctions », with a warning: the core holds no such connection.

## Sources

- MCP specification 2025-11-25, « Security Best Practices » and « Authorization »: <https://modelcontextprotocol.io/specification/2025-11-25/basic/security_best_practices>
