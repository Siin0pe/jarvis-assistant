# Web search for `jarvis.websearch` (JAR-24)

Measured on 2026-12-08. Research for the plugin, not a decision record: the
plugin follows ADR-0004 (a built-in MCP server) and ADR-0030 (its output is
untrusted). The machine was the shared Linux development container (a
datacenter address, four cores shared by other workers), so latency and block
rates are **estimates for a user's home machine**, never pass/fail numbers.

## What V1 needs

- Search with no server to host and no API key: a fresh install works.
- Fetch and clean one page, and return it as an MCP `resource_link` for the
  answer's sources (JAR-170).
- When the engine refuses, give a text and a link that opens the search in the
  browser (the ticket's fallback).
- One tool call lasts at most 30 s (spec §6.2); every test uses a local fake
  HTTP server.

## DuckDuckGo's HTML endpoint

`ddgs` (Python, the maintained successor of `duckduckgo_search`) speaks to
`https://html.duckduckgo.com/html/` with a **POST** whose form is `q` (the
query), `b` (empty) and `l` (a region); it reads `div.result` blocks, an
`h2` title, an `a.result__a` address and an `a.result__snippet`, and drops
`duckduckgo.com/y.js` advertisements. Its result addresses are
`https://duckduckgo.com/l/?uddg=<percent-encoded target>&rut=…`, so the target
is the `uddg` query parameter, decoded.

Measured directly from the container with a browser `User-Agent`:

| Request | Status | Time | Body | What came back |
|---|---|---:|---:|---|
| `GET html.duckduckgo.com/html/?q=test+rust` | 202 | 0.21 s | 15,115 B | `challenge-form`, `anomaly.js` |
| `GET lite.duckduckgo.com/lite/?q=test+rust` | 202 | 0.29 s | 15,091 B | the same challenge |
| `POST html.duckduckgo.com/html/` (`q=test+rust&b=&kl=fr-fr`) | 202 | 0.28 s | 15,107 B | the same challenge |
| `POST lite.duckduckgo.com/lite/` (`q=test+rust&kl=fr-fr`) | 202 | 0.33 s | 15,096 B | the same challenge |

So **4 of 4** direct searches were blocked from this address. The block is the
IP's, not the request's: the same browser `User-Agent` that a home browser uses
was sent. A browser-like UA is still kept, because the endpoint also answers
non-browser clients with the challenge.

To see that the endpoint itself still works elsewhere, the same query through
`r.jina.ai` (a reader proxy, not a route the plugin uses) returned HTTP 200 in
3.05–3.33 s, 10.5–15.0 KB of Markdown, with the expected `uddg` links.

### French result quality

`quel fromage français a le plus mauvais goût` through the same proxy gave
eight French results, all on the question: Marmiton, Tout un fromage (twice),
Very Gourmand, La boite du fromager, Épicerie Monna, Les brisants, Charcuterie
Melsat. No English result and no advertisement in the first eight. This is a
spot check, not a ranking benchmark.

## Other engines, from the same address

| Engine | Status | Time | Body | Verdict |
|---|---|---:|---:|---|
| Bing (`bing.com/search?q=…`) | 200 | 0.26–0.36 s | ~136 KB | answers; markup heavy and consent/JS variants |
| Brave Search | 429 | 0.36 s | 91 KB | rate-limited |
| Mojeek | 200 | 0.27 s | 5.5 KB | a CAPTCHA page |
| Ecosia | 403 | 0.19 s | 4.1 KB | firewall |
| Startpage | 200 | 0.35 s | 22 KB | challenge |
| Qwant | 200 | 0.27 s | 232 KB | JavaScript application, no results in the HTML |
| Marginalia | 302 | 0.20 s | 145 B | redirect |

Bing is the only one that answered with results here, but it needs its own
markup parser, its consent page and its terms of use; it was not chosen for V1.
The plugin's fallback (open the search in the browser) is what the measured
blocks make necessary.

## Crates surveyed

crates.io on 2026-12-08:

| Crate | Version | License | Last release | Recent downloads | Rust | Verdict |
|---|---|---|---:|---:|---|---|
| `duckduckgo` | 0.3.5 | MIT | 2026-11-16 | 2.9 k | — | Instant Answer API, not web results; a CLI/SDK |
| `duckduckgo_search` | 0.1.3 | MIT | 2024-07-20 | 183 | — | stale, two releases |
| `rust-websearch` | 0.1.2 | MIT | 2026-08-29 | 1.5 k | — | DDG multi-backend + SearXNG, but `reqwest` 0.12, `scraper` 0.22 (ISC), hardcoded endpoints, optional Servo; 0.1.x |
| `websearch` | 0.1.1 | MIT | 2025-09-15 | 3.0 k | — | many providers, pulls `chrono` (RUSTSEC-2026-0543) and API-key providers |
| `readability` | 0.3.0 | MIT/Apache-2.0 | 2023-12-20 | 297 k | — | arc90 port, no release since 2023 |
| `readability-rust` | 0.1.0 | MIT | 2025-07-22 | 68.8 k | — | a one-release port |
| `dom_smoothie` | 0.20.0 | MIT | 2026-11-21 | 834 k | 1.85 | readability port, maintained; chosen |
| `dom_query` | 0.30.0 | MIT | 2026-11-19 | 23.4 M | 1.85 | the HTML parser under `dom_smoothie`; chosen through it |
| `htmd` | 0.7.0 | Apache-2.0 | 2026-11-29 | 10.6 M | — | HTML→Markdown; not needed, `dom_smoothie` gives formatted text |
| `scraper` | 0.29.0 | ISC | 2026-10-21 | 12.5 M | — | would need a `deny.toml` license exception; avoided |

## What was built

- A small `DuckDuckGo` HTML client in the plugin, mirroring `ddgs`'s
  DuckDuckGo backend: POST `q` and `b`, `div.result` blocks, `uddg` decoded,
  `y.js` advertisements dropped, one address once, at most ten results.
- `dom_smoothie` (with `TextMode::Formatted`) to clean a page: its title, its
  site name and its article text, with scripts, navigation and footers gone.
- A browser fallback (`https://duckduckgo.com/?q=…`) as text plus an MCP
  `resource_link` when a search is blocked or unreachable.
- The 30 s a tool gets (spec §6.2) as the whole request's timeout; a page is
  read up to 2 MiB and its text kept up to 96 KiB (proposed; see below); a
  query is refused past 400 characters, the call rule's longest request
  (JAR-95).
- A guard against reading `localhost`, literal private, link-local, loopback,
  multicast or documentation addresses, on the first address and after each
  redirect. A host name that resolves to a private address is not caught:
  resolving before connecting races the connection. This is not a security
  boundary, only a refusal of the obvious local targets a page may name.

## Open points

- **Block rate on a user's address** is unmeasured. This container was blocked
  4 of 4; a home connection usually is not. The fallback covers it; a later
  version may try `lite.duckduckgo.com` or another engine.
- **Client cookies and `vqd`**: `ddgs` keeps a session; this client sends one
  request. If a user sees frequent challenges, a cookie jar and the token flow
  are the next step.
- **JavaScript pages** give little text: no browser is run, so a single-page
  application may clean to its shell. The tool says when it has no readable
  text.
- **PDF and other documents** are refused (`UnsupportedContent`), not parsed.
- **The 2 MiB page and 96 KiB text limits are proposals** (JAR-24) to confirm:
  2 MiB is about 70 times the HTTP Archive's median HTML document, so only a
  runaway page reaches it; 96 KiB is the whole 32,768-token context at the
  core's one token per three bytes (JAR-201), and the core cuts a tool result
  to half of it anyway.
- **One engine, no API key**: a search that is blocked offers the browser
  rather than a second engine. Adding Bing or a SearXNG instance is a later
  choice, with its own markup and terms.

## Sources

- `ddgs`, `ddgs/engines/duckduckgo.py` (read 2026-12-08): POST payload, XPath
  of the results, advertisement filter.
- crates.io API metadata and versions, 2026-12-08.
- HTTP Archive, page weight (median HTML document): the 2 MiB proposal's
  reference point.
- Project specification §6.2 (30 s per tool); JAR-95 (400-character request);
  JAR-170 (`resource_link`); JAR-201 (token estimate and the half result cut).
