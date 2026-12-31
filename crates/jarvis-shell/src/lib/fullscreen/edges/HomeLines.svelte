<script lang="ts">
  // The lines under the clock: at most three, in the core's order, each with
  // its optional marker and its text. A line declared to open a window is a
  // button; a credit link is an anchor; a line past its end or hidden by the
  // settings shows nothing.
  import { externalClick } from "../../bridge/external";
  import { localized } from "../../localized";
  import type { HomeEntry } from "../../protocol/HomeEntry";
  import type { Lang } from "../../protocol/Lang";
  import type { PluginId } from "../../protocol/PluginId";
  import { visibleLines } from "./home";

  let {
    lines,
    hidden = [],
    now,
    lang,
    credits = {},
    onopen,
  }: {
    /** The lines the core keeps, in the order of the settings. */
    lines: readonly HomeEntry[];
    /** The sources the user hid (« Affichage », « Lignes sous l'heure »). */
    hidden?: readonly PluginId[];
    /** The header's time, for the lines' end. */
    now: number;
    /** Jarvis's language, for the texts and the marker. */
    lang: Lang;
    /** The credit links the manifests declare, by source. */
    credits?: Readonly<Record<PluginId, string>>;
    /** Opens the window of the source a line names. */
    onopen?: (source: PluginId, anchor: HTMLElement) => void;
  } = $props();

  const shown = $derived(visibleLines(lines, hidden, now));
</script>

{#if shown.length > 0}
  <div class="home-lines">
    {#each shown as line (line.source)}
      {@const lead = line.lead === null ? "" : localized(line.lead, lang)}
      {@const text = localized(line.text, lang)}
      {@const url = line.open === "credit" ? credits[line.source] : undefined}
      {#if line.open === "window"}
        <button
          type="button"
          class="line link"
          onclick={(event) => onopen?.(line.source, event.currentTarget as HTMLElement)}
        >
          {#if line.lead !== null}<b>{lead}</b>{" "}{/if}{text}
        </button>
      {:else if url !== undefined}
        <a
          class="line link"
          href={url}
          target="_blank"
          rel="noreferrer"
          onclick={externalClick(url)}
          onauxclick={externalClick(url)}
        >
          {#if line.lead !== null}<b>{lead}</b>{" "}{/if}{text}
        </a>
      {:else}
        <p class="line">
          {#if line.lead !== null}<b>{lead}</b>{" "}{/if}{text}
        </p>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .home-lines {
    display: grid;
    justify-items: start;
    gap: var(--space-4);
    max-width: 100%;
    margin-top: var(--space-8);
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .line {
    max-width: 100%;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: inherit;
  }

  .line b {
    font-weight: var(--weight-regular);
    color: var(--color-text-soft);
    font-variant-numeric: tabular-nums;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    text-align: left;
    text-decoration: none;
    cursor: pointer;
  }

  .link:hover {
    color: var(--color-text);
  }
</style>
