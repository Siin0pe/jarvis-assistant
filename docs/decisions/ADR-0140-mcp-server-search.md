# ADR-0140: Jarvis looks for a service's MCP server in the official registry

- Status: Proposed; the official list written in the core (point 4) superseded by [ADR-0187](ADR-0187-known-services-in-the-adapter.md)
- Date: 2026-12-24
- Ticket: JAR-584 (part of JAR-560)

## Context

« Connecte-toi à Notion » needs the address of Notion's MCP server. Jarvis takes an address from the user alone ([ADR-0105](ADR-0105-connection-proposed-by-the-model.md), point 7), because the model once made up a host that anyone could have bought. The catalogue ([ADR-0104](ADR-0104-connection-catalogue.md)) holds Google's two servers only.

## Decision

1. **The core searches, with `connection.search { service }`** (`ServerSearch`, `jarvis-core/src/connections/search.rs`), for the add window and for Jarvis. The catalogue first, whatever the case and whether words are joined by a space, a hyphen or an underscore: a service it holds is answered from it, and the registry is not asked, even when this build cannot sign in to it. `connection.search_cancel` stops the commands' searches.
2. **The registry is the official MCP one**, `registry.modelcontextprotocol.io`, read with `GET /v0.1/servers` (`search`, `version=latest`, `limit=100`, one page) through the `ServerRegistry` port (`jarvis-plugins`' `McpRegistry`): free, no key, its data in CC0, a namespace proven by DNS, HTTP or a GitHub account. It is in preview, asks host applications to read it through an aggregator, and moderates little. Jarvis reads it directly all the same, only when a search is asked. No redirect is followed, and only the service's name, or its namespace, is sent.
3. **What is kept of it**: an entry whose status is `active`, served over `streamable-http` at a public `https` address (`ConnectionUrl::is_public`: a domain name of two labels or more, never a local network's name or an IP address), with no `{variable}` and no required header (an optional one is not sent). An address on a catalogue server's host is left out: Jarvis asks for that server's sign-in before it sends anything, so the check would not prove the address speaks MCP. Its unknown fields are ignored, and an entry that lacks a field Jarvis reads is left out. The first such address of an entry is taken.
4. **« Officiel » comes from a list written in the core** (`connections/official.rs`): a service, the name of its registry entry and its domain. A server is official when it is that entry's and its address is on that domain or a subdomain of it, and it is then given alone: a namespace may hold several servers (Todoist has three). A listed service is asked by that name and has no other server: none passing means « nothing found ». A look-alike name, a site hosted on a shared domain (`*.vercel.app`) or an `io.github.*` namespace is never official.
5. **Any other service gets at most three servers, marked unofficial**: those whose title or end of name is exactly the service, words joined by a hyphen (the registry searches names, which hold no space). The first ten are asked, and the first three that answer are given, in the registry's order.
6. **Each server of the registry is asked in MCP before it is given**, at once: it opens a session, closed right after, or asks for a sign-in and publishes one Jarvis can register for (`connection.inspect`). Metadata alone proves nothing, since rmcp falls back to the page published at the host's root for any path. The check records no connection, keeps no token and opens no browser.
7. **« Nothing found » and « the registry cannot be read » are two answers** (`ConnectionSearch`), with no fallback address and no web search: a trapped page cannot be told from a good one ([ADR-0030](ADR-0030-untrusted-sources-on-the-card.md)).
8. **A server found carries nothing its publisher wrote** but its address and the domain read from its namespace: no title, no description.
9. **ADR-0105's point 7 is replaced in part**, applied by [ADR-0178](ADR-0178-found-server-card-and-resume.md): `connections.add` also takes an address this search gave in the request under way, compared whole; the tool that searches, the guard, the card and the resumed request are described there.

## Consequences

- A service outside the list may give a server anyone published under its name. It is marked, and nothing is added without the user's click.
- Adding an official service is one line of `connections/official.rs`. PayPal (a key asked in a header) and Cloudflare (one server per product) are left out.
- A registry that changes its format gives « nothing found » or « cannot be read », never a wrong address.
- Without a credential store, `connect` fails and no server of the registry passes.
- Only the registry's first page is read: a name past 100 matches may miss a server.
- Not checked: the addresses a domain name resolves to, so a registry entry whose name points to a private network is asked; nor the metadata addresses rmcp reads while it asks, as for `connection.inspect`. An MCP request follows a redirect only when it is a 307 or a 308 to the same origin (rmcp's own policy, kept by Jarvis's client).

## Sources

- [MCP Registry, About](https://modelcontextprotocol.io/registry/about): namespace verification, « not intended to be directly consumed by host applications ».
- [Registry API (OpenAPI)](https://registry.modelcontextprotocol.io/openapi.yaml): `GET /v0.1/servers`, `search` of 3 characters or more, `limit` 100 at most.
- [Terms of service](https://modelcontextprotocol.io/registry/terms-of-service) and [moderation policy](https://modelcontextprotocol.io/registry/moderation-policy).
