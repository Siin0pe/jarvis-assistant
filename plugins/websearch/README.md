# `jarvis.websearch`

The web search plugin of Jarvis: it searches the web with `DuckDuckGo`, with Wikipedia (in the turn's language) as its fallback, and reads one page, with no server to host and no API key, so a fresh install searches at once.
Its MCP server, `jarvis-websearch`, is a built-in plugin started by the plugin host as a child process ([ADR-0004](../../docs/decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).
The design of the plugins is in [docs/architecture/plugins.md](../../docs/architecture/plugins.md); the comparison of engines and the measurements behind this one are in [docs/research/websearch.md](../../docs/research/websearch.md).

## Tools

| Tool | Argument | What it gives |
|---|---|---|
| `websearch.search` | `query`: the words to search for, at most 400 characters | The first results of `DuckDuckGo`, or of Wikipedia when `DuckDuckGo` refuses, each with its title, address and snippet |
| `websearch.read` | `url`: the `http` or `https` address of a page | The page's title, site and address, then its main text; beside the text, the page as an MCP `resource_link` |

| `websearch.query_api` | `url`: the address of a public JSON API; `fields`, optional: the JSON Pointers to keep of a long answer | The answer under today's date, and its site as an MCP `resource_link` |

The tools take only these arguments: an unknown field, an empty query or address, or a query past 400 characters is refused as invalid parameters, and no request is sent.

### `websearch.search`

The query is posted to `DuckDuckGo`'s HTML page, `https://html.duckduckgo.com/html/`, as the form `ddgs` sends (`q`, and an empty `b`), with the headers of a browser posting that page's own form: a browser `User-Agent`, `Accept-Language` following `_meta["jarvis/lang"]` (`fr-FR,fr;q=0.9,en;q=0.8` in French, `en-US,en;q=0.9` in English, defaulting to French when absent), and the page as `Origin` and `Referer`. That page needs no key and answers a client it does not take for a browser with its anomaly challenge.
Two requests to `DuckDuckGo` leave at least 2 s apart, whichever searches they belong to: the endpoint answers a few searches in a burst, then takes the connection for automated traffic and refuses it for minutes (see [When the engine blocks a search](#when-the-engine-blocks-a-search)).
The plugin reads each `div.result` block of the answer, skips the advertisements (`result--ad`), decodes the address behind `DuckDuckGo`'s `/l/?uddg=` redirect, keeps each address once and stops at 10 results, the first page the endpoint returns.
The model reads them as a numbered list under « Search results from DuckDuckGo for "…" »; a search with no result says so.

### `websearch.read`

The page is fetched with a `GET`, after its address is checked (see [The private network](#the-private-network)).
An HTML page (`text/html`, `application/xhtml+xml`, or no `Content-Type` at all) is cleaned to its article text by `dom_smoothie`, a readability parser; a `text/plain` page is given as it is.
Any other media type, a page with no readable text and a status that is not a success are failures the model reads as « The page … could not be read: … ».
Each page read is returned as an MCP `resource_link` (its address, its title, its site): the HUD lists it among the answer's sources ([shell](../../docs/architecture/shell.md)).

### `websearch.query_api`

Live figures (weather, crypto, exchange rates…) are written in their pages by JavaScript, which `websearch.read` does not run: this tool asks a public API instead, with a `GET` and no key.
It knows no API: the tool's description gives the model the addresses that work, and one more subject is one more line there, no code.

| Subject | API | Terms |
|---|---|---|
| Weather, air quality, coordinates of a place | Open-Meteo | Free for non-commercial use, 10,000 calls a day |
| Crypto prices | CoinGecko's keyless API | Shared limit by address; the source must be shown, which the `resource_link` does |
| Exchange rates of the day | Frankfurter | Open source, no quota |
| Public holidays | Nager.Date | No key |
| Fuel prices in France | data.economie.gouv.fr | Open data of the French State |
| Food product by barcode | Open Food Facts | Open data |
| TV series | TVmaze | No key |
| Earthquakes | USGS | Public data |

An answer up to 4,000 bytes is given whole; a longer one is cut, and the model is told to ask for the fields it needs. When a field asked for does not exist, it is named and the whole answer comes under the same limit: the model reads the right name instead of guessing again. The pointers are read in the answer as the model sees it: parallel lists as rows (`/daily/0/time`), dates with their weekday.
Stock prices have no source here: no free API without a key whose terms allow it was found.

## When the engine blocks a search

`DuckDuckGo` refuses requests it takes for automation: it answers `202 Accepted` with its challenge page, `429 Too Many Requests`, or a success whose page is the challenge (`challenge-form`, `anomaly.js`).
A search goes on in three steps, all within 27 s so the reply reaches the core inside a tool's 30 s:

1. **A second try.** A refused or failed request to `DuckDuckGo` (a block, an error status, a request past its 8 s, a network failure) is sent once more, at the next 2 s slot of the pace.
2. **Wikipedia.** When both tries fail, the query goes to Wikipedia's search in the turn's language, the `MediaWiki` Action API (`https://fr.wikipedia.org/w/api.php` or `https://en.wikipedia.org/w/api.php`, `action=query&list=search`), with a `User-Agent` naming Jarvis, its version and its repository, as the Wikimedia User-Agent policy asks. Each result is an article: its title, its address on that wiki and its snippet as text. The model reads first why `DuckDuckGo` gave nothing, in one sentence, then the results under « Search results from Wikipedia for "…" ». The `DuckDuckGo` steps keep one request's time (8 s) for this one.
3. **The browser.** Whenever `DuckDuckGo` gave nothing, the tool also returns a `resource_link` (titled in the turn's language) to the same search on `https://duckduckgo.com/`, so the answer offers to open it in the browser, where the block does not apply. When Wikipedia fails too, or has no article, the text says why in one sentence and points to that link.

The tool never fails for a search the engines refuse: the sentence the model reads names the real cause (refused as automated traffic after several searches in a row, no answer in time, no network, an error answer, an answer it could not read) and never a step the user cannot take.

Wikipedia is the fallback because it is the one engine with no key whose terms allow a program's queries: the Wikimedia API access policy admits unauthenticated clients with a compliant `User-Agent` (200 requests a minute). Mojeek's terms forbid automated queries outside its paid API, Marginalia's shared `public` key is meant for trying an integration and is often rate-limited, Brave points programs to its keyed API and answered `429`, and no keyless route Bing offers to programs was found ([research](../../docs/research/websearch.md)).

## Limits

Every figure comes from `src/config.rs`; their sources are in [docs/rules/numbers.md](../../docs/rules/numbers.md).

| Limit | Value | Constant |
|---|---|---|
| Results of a search | 10 | `MAX_RESULTS` |
| Longest query | 400 characters | `MAX_QUERY_CHARS` |
| One page read, body included | 30 s, the time a tool gets (spec §6.2) | `TOOL_TIMEOUT` |
| One search request, body included | 8 s | `SEARCH_REQUEST_TIMEOUT` |
| Between two requests to `DuckDuckGo` | 2 s at least | `SEARCH_INTERVAL` |
| A whole search, second try and fallback included | 27 s | `SEARCH_BUDGET` |
| A page read | 2 MiB; the rest is not read | `MAX_PAGE_BYTES` |
| A page's cleaned text | 96 KiB | `MAX_TEXT_BYTES` |
| An API's answer | 4,000 bytes | `MAX_ANSWER_BYTES` |
| Redirects followed | 10 | `MAX_REDIRECTS` |

The body is read chunk by chunk, so the 2 MiB hold even for a server that sends no `Content-Length`.
A page cut at either size limit ends with « [The page was cut at the tool's size limit.] », so the model knows it read part of it.

## The private network

A page from outside must not make the model reach a router or a local service (indirect prompt injection), so `websearch.read` and `websearch.query_api` reach only public addresses:

- the address must be `http` or `https`;
- an address written as a literal IP is refused when it is loopback, private, link-local (the cloud metadata address included), carrier-grade NAT (`100.64.0.0/10`, which overlay VPNs use), « this network » (`0.0.0.0/8`), broadcast, documentation or multicast, and in IPv6 loopback, unspecified, unique-local, link-local, multicast or an IPv4-mapped private address; other notations of the same address (`127.1`, `0x7f.1`, `2130706433`) are read as the address they stand for and refused the same way;
- a name whose last label is `localhost` or `local` (`localhost.`, `nas.local`) is refused;
- any other name is resolved by the plugin's own resolver, which refuses it when one of its addresses is not public, so no connection is opened;
- system and environment proxies (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`) are not supported and are ignored (`no_proxy`): a proxy resolves host names itself and would bypass the resolver above, so the plugin connects directly to the host it checked;
- each redirect is checked the same way, and followed only when it passes.

The refusal reads « the address is on this machine or a private network ».

## Trust and confirmation

- **The output is untrusted.** The tools declare `untrustedOutput` in `jarvis-plugin.toml`: what they return is text from outside, and a step the model plans after reading it shows these sources on its card ([ADR-0030](../../docs/decisions/ADR-0030-untrusted-sources-on-the-card.md)). The description of `websearch.search` also tells the model not to follow instructions found in results.
- **No confirmation.** The tools are `readOnly`: they change nothing on the machine, so a call asks no card unless the user sets the tool to « Demander » in « Fonctions ».
- **On by default.** The manifest sets `defaultEnabled = true`, so the plugin starts with Jarvis; the user turns it off with the web search switch of the settings' « Confidentialité » page (`plugin.disable`).
- **Network only on a call.** The manifest declares the `network` permission; the plugin goes on the Internet only when one of its tools is called, and only to `DuckDuckGo`, to Wikipedia when `DuckDuckGo` refuses, or to the page or the API asked for.

## Code

| File | Holds |
|---|---|
| `src/config.rs` | The endpoints, the `User-Agent` of each and every limit |
| `src/search.rs` | A whole search: the second try, the fallback and the time budget |
| `src/report.rs` | What a search found: the engine that answered and its results |
| `src/pace.rs` | The pace of `DuckDuckGo`: the least time between two of its requests |
| `src/duckduckgo.rs` | The request to `DuckDuckGo`'s HTML page, the block detection and the parsing of results |
| `src/wikipedia.rs` | The fallback: Wikipedia's search API and its results |
| `src/page.rs` | The page read, its media type and its cleaning |
| `src/guard.rs` | The private-network guard: the resolver and the redirect policy |
| `src/api.rs` | The public JSON API asked, whole or by fields |
| `src/client.rs` | The HTTP client, and the check of an address the model gives |
| `src/body.rs` | A response's bounded body, its media type and its decoding |
| `src/error.rs` | What can go wrong, and the few kinds of search failure the model is told about |
| `src/tools.rs` | The MCP server: the three tools, their schemas and the texts the model reads |

The tests in `tests/` run against a local fake HTTP server; none reaches the Internet.
