<script lang="ts">
  // The weather of the user's city, under the header's date: temperature,
  // sky and the service, linked as its licence asks (CC BY 4.0), then the
  // place found and the time of the reading. A reading too old shows nothing.
  import { externalClick } from "../../bridge/external";
  import type { Lang } from "../../protocol/Lang";
  import type { WeatherReading } from "../../protocol/WeatherReading";
  import { texts } from "../../texts";
  import { formatDegrees, formatUpcoming } from "./clock";

  /** A reading this old is no longer the weather (docs/rules/numbers.md). */
  const STALE_AFTER_MS = 60 * 60_000;
  const SERVICE = "https://open-meteo.com/";

  let {
    reading,
    now,
    lang,
  }: {
    /** The latest reading; `null` when there is none. */
    reading: WeatherReading | null;
    /** The header's time. */
    now: number;
    /** Jarvis's language. */
    lang: Lang;
  } = $props();

  // As far in the future: the clock was set back since the reading.
  const shown = $derived(
    reading !== null && Math.abs(now - reading.readAtMs) < STALE_AFTER_MS ? reading : null,
  );
</script>

{#if shown !== null}
  <div class="weather">
    <p class="sky">
      <span class="visually-hidden">{texts.weather.label}{" "}</span>
      <span class="num">{formatDegrees(shown.temperatureC, lang)}</span>
      <span>{texts.weather.sky(shown.sky)}</span>
      <a href={SERVICE} target="_blank" rel="noreferrer" onclick={externalClick(SERVICE)} onauxclick={externalClick(SERVICE)}
        >{texts.weather.service}</a
      >
    </p>
    <p class="source">
      <span class="place">{shown.place}</span>
      <span class="visually-hidden">{texts.weather.readAt}{" "}</span>
      <span class="num">{formatUpcoming(shown.readAtMs, now, lang)}</span>
    </p>
  </div>
{/if}

<style>
  .weather {
    max-width: 100%;
    margin-top: var(--space-4);
    line-height: var(--leading-list);
  }

  p {
    display: flex;
    align-items: baseline;
    gap: var(--space-8);
    margin: 0;
  }

  .sky {
    font-size: var(--text-body);
  }

  .source {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  /* Never cut: the user checks the region and country found. */
  .place {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  /* A link inside a line of text: as tall as its click target. */
  a {
    display: inline-flex;
    align-items: center;
    min-height: var(--target-inline);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
