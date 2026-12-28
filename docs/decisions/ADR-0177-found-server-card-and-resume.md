# ADR-0177: The model finds a service's server, offers it on a card, and resumes the request

- Status: Proposed
- Date: 2026-12-28
- Ticket: JAR-585 (part of JAR-560)
- Replaces point 7 of [ADR-0105](ADR-0105-connection-proposed-by-the-model.md) and extends [ADR-0134](ADR-0134-account-linked-for-a-request.md) to `connections.add`

## Context

« Connecte-toi à Notion » has no address to give: the user names a service, not a server. `connection.search` ([ADR-0140](ADR-0140-mcp-server-search.md)) finds a service's server in the catalogue and the official MCP registry, but only the add window could use it. The model needs a tool to ask for it, the card must say where the found server comes from, and a connection added for a request must let the request go on, as a linked account does.

## Decision

1. **`connections.find { service }` is a core tool** (`CoreToolName::ConnectionsFind`, `connections_tool.rs`), offered while the search answers it (`ConnectionLink`, bound by `ServerSearch::answer_tool`). It asks `connection.search`'s service for a service's name and gives the model the service, each server's whole address, its publisher domain and whether it is official, never the publisher's description. Its result is `untrusted_output` (ADR-0030): a third party chose the address.
2. **A search does not start after text from outside in the same request.** A `connections.find` after an untrusted result of the same turn is refused with a reason before the gate (`agent/given.rs`), and one that would run after an untrusted step of the same plan is refused as well (`agent/run/plan.rs`). The registry is not asked; the model tells the user and asks for the server's address.
3. **Found addresses live for the request only.** `ConnectionLink` keeps the servers found for a turn and forgets them when the turn ends (`agent/run.rs`). `connections.add` takes an address whose host is in the user's messages (ADR-0105 point 7), or whose whole address equals a server found in the same request. A made-up address, one from an earlier request, another path of the same host or one read from a tool or a page gives no card.
4. **The card of a found server takes its fields from the search.** `PlannedCall.connection` carries a protocol `ConnectionCard { service, server }`, filled by `permissions/connections_card.rs` from the servers of the turn, never from the model's arguments. The HUD card shows the service, the address, where it was found, whether it is official and the account; a non-official server carries the warning and « Ajouter quand même ». The click remains the only answer: a spoken « oui » is refused and there is no « toujours ».
5. **The turn waits for the connection, then resumes the request.** `connections.add` starts the connection and follows its state like `connections.link` (ADR-0134): the 30 s of a tool call do not bound it, the wait is bounded by `LINK_WAIT` (11 min), the sign-in page's wait notice says how to stop, and « stop » ends the turn at once. Once connected, the connection's tools join the turn, the prompt is written again and the model goes on with the request; a failure says why.

## Consequences

- « Connecte-toi à Notion » takes a search, one click on a card, a sign-in if Notion asks one, then the model goes on with the request. The model reads no server description.
- The prompt holds one more tool definition; the longest prompt stays within 2,500 estimated tokens.
- `PROTOCOL_VERSION` is 81: `PlannedCall.connection` is a new serialized field.
- Not tried with a real Notion account in the application; the tests use a fake registry and connector.

## Alternatives considered

- **Let the model repeat an address a previous search or a page gave.** The address could come from an earlier request or from text the user never saw; the turn's whole-address guard keeps the search's result the only source beside the user.
- **Search after an untrusted read.** A page or a mail could steer the search toward a server of its own; refusing the search keeps the user's request the source of the service name.
- **Return immediately after adding**, as before. The user would have to repeat the request once the sign-in finished; the wait is the one ADR-0134 already holds for accounts.

## Sources

- [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md), [ADR-0105](ADR-0105-connection-proposed-by-the-model.md), [ADR-0134](ADR-0134-account-linked-for-a-request.md), [ADR-0140](ADR-0140-mcp-server-search.md).
