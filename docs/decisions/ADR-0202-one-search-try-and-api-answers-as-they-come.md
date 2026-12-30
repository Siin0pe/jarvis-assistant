# ADR-0202: A web search is one request, and an API's answer is given as it came

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-800
- Supersedes: the Wikipedia fallback of point 2 of [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md)

## Context

`jarvis.websearch` tried a refused search a second time, then asked Wikipedia, and the model learned the source afterwards. `websearch.query_api` turned an answer's lists of equal length into rows and added weekdays to its dates, changing the meaning of lists that were not series. The developer decided on 30 December 2026 to remove both, with no replacement and no measure.

## Decision

1. **A search is one request to `DuckDuckGo`.** A failure says why and offers the search in the browser. The 2 s between two requests stays.
2. **`websearch.query_api` gives the answer as it came**, within 4,000 bytes. The fields asked for are read in it.
3. **The rest of point 2 of ADR-0169 stays**: `Accept-Language` and the browser link follow the turn's language.

## Consequences

- A passing refusal of the site is no longer caught up.
- The model may read the wrong rank of a list in an API's answer. Not measured.

## Sources

- JAR-800.
