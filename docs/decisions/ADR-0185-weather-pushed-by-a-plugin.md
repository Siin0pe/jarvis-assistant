# ADR-0185: The weather is a plugin of its own, which pushes what it read from Open-Meteo

- Status: Proposed; the choice of the first place in point 3 superseded by [ADR-0208](ADR-0208-missing-choice-asked-not-guessed.md); the display and push superseded by [ADR-0210](ADR-0210-lines-under-the-clock.md)
- Date: 2026-12-29
- Ticket: JAR-542
- Completes: [ADR-0151](ADR-0151-upcoming-item-pushed-by-plugins.md) (a datum pushed by a plugin)

## Context

The full screen shows the weather without being asked. Nothing may go online before the user chose a city, the position is never guessed, and a value is never made up or shown once old. The core holds no business features (spec §5, principle 1). `websearch.query_api` already asks Open-Meteo, but through the model, and `jarvis.websearch` is on by default.

## Decision

1. A plugin of its own, `jarvis.weather`, shipped, off by default, with no tool and one required setting, the city: without it the core does not start it. Turning it on and typing the city is the consent; no permission card.
2. **Open-Meteo**, free without a key for non-commercial use (a free open source application is read as one), on two hosts, its geocoding and its forecast, over HTTPS and following no redirect. The city's name goes to the first, its coordinates to the second.
3. The first place the geocoding gives is taken; its name, region and country are shown, so a wrong one is seen. A city with no place is said once, by an error notice, and asked no more.
4. The plugin reads every 15 minutes and repeats its reading each minute with `notifications/jarvis/weather` (`PluginWeather { reading }`), accepted only with the `notify` permission. A read that fails is tried again the next minute and keeps the old reading with its old time.
5. The core keeps the latest reading of each plugin that runs, cuts a place at 300 characters and publishes `weather.changed { reading }`; `status` carries it. A plugin that starts again, fails or is turned off loses its reading.
6. The screen shows temperature, sky, place, time of the reading and a link to Open-Meteo (CC BY 4.0), and hides them once the reading is 60 minutes old, or that far ahead (a clock set back): nothing is written rather than « unavailable ».
7. `weather.changed` is in the widgets' `conversation` scope: it names the user's city.

## Consequences

- With no network the line stays at most an hour, then goes. Nothing says why.
- The place shows on a shared screen; turning the plugin off removes it, and the minimal view hides it with the clock.
- Open-Meteo keeps its logs, coordinates included, 90 days.
- Another datum under the date is a protocol type and event, a relay, a board and its supervision in the core, and a store and component in the HUD.
- The protocol version rises.

## Sources

- <https://open-meteo.com/en/terms>: non-commercial use, under 10,000 calls a day.
- <https://open-meteo.com/en/licence>: CC BY 4.0, a link next to the data; GeoNames credited.
- <https://open-meteo.com/en/docs>: current conditions from data by the quarter hour; WMO weather codes.
- <https://open-meteo.com/en/docs/geocoding-api>: `name`, `count`, `language`; location data from GeoNames.
