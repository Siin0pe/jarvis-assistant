# `jarvis.websearch`

The web search plugin of Jarvis: it searches the web with `DuckDuckGo` and reads one page, with no server to host and no API key, so a fresh install searches at once.
Its MCP server, `jarvis-websearch`, is a built-in plugin started by the plugin host as a child process ([ADR-0004](../../docs/decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).
The design of the plugins is in [docs/architecture/plugins.md](../../docs/architecture/plugins.md); the comparison of engines and the measurements behind this one are in [docs/research/websearch.md](../../docs/research/websearch.md).

## Tools

| Tool | Argument | What it gives |
|---|---|---|
| `websearch.search` | `query`: the words to search for, at most 400 characters | The first results of `DuckDuckGo`, each with its title, address and snippet |
| `websearch.read` | `url`: the `http` or `https` address of a page | The page's title, site and address, then its main text; beside the text, the page as an MCP `resource_link` |

Both tools take only their one argument: an unknown field, an empty query or address, or a query past 400 characters is refused as invalid parameters, and no request is sent.

### `websearch.search`

The query is posted to `DuckDuckGo`'s HTML page, `https://html.duckduckgo.com/html/`, as the form `ddgs` sends (`q`, and an empty `b`), with a browser `User-Agent`: that page needs no key and answers a client it does not take for a browser with its anomaly challenge.
The plugin reads each `div.result` block of the answer, skips the advertisements (`result--ad`), decodes the address behind `DuckDuckGo`'s `/l/?uddg=` redirect, keeps each address once and stops at 10 results, the first page the endpoint returns.
The model reads them as a numbered list under « Search results from DuckDuckGo for "…" »; a search with no result says so.

### `websearch.read`

The page is fetched with a `GET`, after its address is checked (see [The private network](#the-private-network)).
An HTML page (`text/html`, `application/xhtml+xml`, or no `Content-Type` at all) is cleaned to its article text by `dom_smoothie`, a readability parser; a `text/plain` page is given as it is.
Any other media type, a page with no readable text and a status that is not a success are failures the model reads as « The page … could not be read: … ».
Each page read is returned as an MCP `resource_link` (its address, its title, its site): the HUD lists it among the answer's sources ([shell](../../docs/architecture/shell.md)).

## When the engine blocks a search

`DuckDuckGo` refuses requests it takes for automation: it answers `202 Accepted` with its challenge page, `429 Too Many Requests`, or a success whose page is the challenge (`challenge-form`, `anomaly.js`).
The plugin then gives no error: the tool succeeds with a text saying the search could not be done and why, and a `resource_link` to the same search on `https://duckduckgo.com/`, so the answer offers to open it in the browser.
A network failure or another error status of the search gives the same text and link.
The plugin does not retry and does not switch engines.

## Limits

Every figure comes from `src/config.rs`; their sources are in [docs/rules/numbers.md](../../docs/rules/numbers.md).

| Limit | Value | Constant |
|---|---|---|
| Results of a search | 10 | `MAX_RESULTS` |
| Longest query | 400 characters | `MAX_QUERY_CHARS` |
| One request, body included | 30 s, the time a tool gets (spec §6.2) | `TOOL_TIMEOUT` |
| A page read | 2 MiB; the rest is not read | `MAX_PAGE_BYTES` |
| A page's cleaned text | 96 KiB | `MAX_TEXT_BYTES` |
| Redirects followed | 10 | `MAX_REDIRECTS` |

The body is read chunk by chunk, so the 2 MiB hold even for a server that sends no `Content-Length`.
A page cut at either size limit ends with « [The page was cut at the tool's size limit.] », so the model knows it read part of it.

## The private network

A page from outside must not make the model reach a router or a local service (indirect prompt injection), so `websearch.read` reads only public addresses:

- the address must be `http` or `https`;
- an address written as a literal IP is refused when it is loopback, private, link-local (the cloud metadata address included), carrier-grade NAT (`100.64.0.0/10`, which overlay VPNs use), « this network » (`0.0.0.0/8`), broadcast, documentation or multicast, and in IPv6 loopback, unspecified, unique-local, link-local, multicast or an IPv4-mapped private address; other notations of the same address (`127.1`, `0x7f.1`, `2130706433`) are read as the address they stand for and refused the same way;
- a name whose last label is `localhost` or `local` (`localhost.`, `nas.local`) is refused;
- any other name is resolved by the plugin's own resolver, which refuses it when one of its addresses is not public, so no connection is opened;
- each redirect is checked the same way, and followed only when it passes.

The refusal reads « the address is on this machine or a private network ».

## Trust and confirmation

- **The output is untrusted.** Both tools declare `untrustedOutput` in `jarvis-plugin.toml`: what they return is text from outside, and a step the model plans after reading it shows these sources on its card ([ADR-0030](../../docs/decisions/ADR-0030-untrusted-sources-on-the-card.md)). The description of `websearch.search` also tells the model not to follow instructions found in results.
- **No confirmation.** Both tools are `readOnly`: they change nothing on the machine, so a call asks no card in any validation mode but the one that asks for every call.
- **On by default.** The manifest sets `defaultEnabled = true`, so the plugin starts with Jarvis; the user turns it off with the web search switch of the settings' « Confidentialité » page (`plugin.disable`).
- **Network only on a call.** The manifest declares the `network` permission; the plugin goes on the Internet only when one of its tools is called, and only to `DuckDuckGo` or the page asked for.

## Code

| File | Holds |
|---|---|
| `src/config.rs` | The endpoints, the browser `User-Agent` and every limit |
| `src/search.rs` | The search request, the challenge detection and the parsing of results |
| `src/page.rs` | The page read, its media type and its cleaning |
| `src/guard.rs` | The private-network guard: the resolver and the redirect policy |
| `src/client.rs` | The HTTP client and its bounded body |
| `src/tools.rs` | The MCP server: the two tools, their schemas and the texts the model reads |

The tests in `tests/` run against a local fake HTTP server; none reaches the Internet.
