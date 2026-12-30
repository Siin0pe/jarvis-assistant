# ADR-0208: A missing target, city or language is asked for, not chosen by the code

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-833
- Supersedes: the web search language rule of point 2 of [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md) and the choice of the first place in point 3 of [ADR-0185](ADR-0185-weather-pushed-by-a-plugin.md)

## Context

Without a precise choice, the screen plugin took the screen of the active window or the primary screen, the weather plugin took the first place with the city's name, and the study and web search plugins fell back to French when the model gave no language. The developer decided on 30 December 2026 to remove these defaults, with no replacement tool, model call or request and no measure.

## Decision

1. **`screen.look` requires a `target`**: `{"kind":"active_window"}` for the screen of the window in use, `{"kind":"screen","number":N}` for a screen from `screen.list`, or `{"kind":"all"}`. A missing or inconsistent target is a tool error. A target of `active_window` still falls back to the primary screen when no window has the focus. Capturing the window behind Jarvis's own when it hides the screen stays, and the result says so.
2. **The weather plugin lists the places a city names**: Open-Meteo's geocoding is asked for up to five places; when some answers bear the typed name (before any comma), longer names holding it are dropped, and after a region or country every other name too, since the service also answers districts and longer names; a town and its airport count once; one place is used and pushed as before, several are named with their region and country in an error notice, once, and none is chosen. The `city` setting stays a text, so a city already saved keeps working.
3. **`study.write_sheet` and `study.write_exercises` require `language`** (`fr` or `en`); the request's language in `_meta` no longer fills it and the plugin has no default language. The quiz's language comes from the request and the call is refused when it is absent.
4. **`websearch.search` takes `language`** (`fr` or `en`) from the model, used for `Accept-Language` and the browser link; a call without it is refused. `_meta["jarvis/lang"]` stays for calls that use it, such as the quiz.

## Consequences

- A missing target, language or an ambiguous city takes one more step: the model asks or lists, or the user adds a region or country in the settings.
- A city whose name matches one place still works unchanged; a city with a common name may need a region or country.
- `screen.look` callers and the `websearch.search` schema change; the protocol version does not.
- No tool, model call or request is added, and nothing is measured here.

## Rejected

- **A settings picker and stored place id, and a `weather.forecast` tool** (audit R74): the developer decided to remove the first-place choice without a replacement, a new tool or a new request.
- **Keeping French or a turn-language fallback**: the model gives the language, or the call is refused.

## Sources

- JAR-833; audits of 29 December 2026: R61, R73, R74.
- [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md), [ADR-0185](ADR-0185-weather-pushed-by-a-plugin.md), [ADR-0096](ADR-0096-study-documents-laid-out-by-the-plugin.md).
