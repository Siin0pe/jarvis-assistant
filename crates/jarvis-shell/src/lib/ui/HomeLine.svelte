<script lang="ts">
  // One line under the clock: its optional marker and its text, cut to one
  // line. With `onopen` it is a button, with `url` a credit link, else a
  // paragraph.
  import { externalClick } from "../bridge/external";

  let {
    lead,
    text,
    url,
    onopen,
  }: {
    /** The marker before the text. */
    lead: string | null;
    text: string;
    /** The address the line opens outside the app. */
    url?: string;
    /** Opens what the line names. */
    onopen?: (anchor: HTMLElement) => void;
  } = $props();
</script>

{#snippet words()}{#if lead !== null}<b class="weight-regular">{lead}</b>{" "}{/if}{text}{/snippet}

{#if onopen !== undefined}
  <button type="button" class="line link" onclick={(event) => onopen(event.currentTarget)}>
    {@render words()}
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
    {@render words()}
  </a>
{:else}
  <p class="line">{@render words()}</p>
{/if}

<style>
  .line {
    max-width: 100%;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: inherit;
  }

  .line b {
    color: var(--color-text-soft);
    font-variant-numeric: tabular-nums;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    text-align: inherit;
    text-decoration: none;
    cursor: pointer;
  }

  .link:hover {
    color: var(--color-text);
  }
</style>
