<script lang="ts">
  // The journey's download bar, under the rail's steps (ADR-0072): every
  // model the install fetches (the language model, the voices, the listening
  // models), with the share done, the bytes and the time left, at each step
  // while a download runs, paused or stopped. It draws `models.state`
  // through `downloadBar` and the theme's `ProgressBar`; `note` is a line the
  // step under way needs beneath it.
  import type { ModelInstall } from "../../protocol/ModelInstall";
  import { texts } from "../../texts";
  import ProgressBar from "../../ui/ProgressBar.svelte";
  import { downloadBar } from "../journey";

  let {
    install = null,
    still = false,
    note = null,
  }: {
    /** The models' installation (`models.state`). */
    install?: ModelInstall | null;
    /** The core or the system asked for less motion. */
    still?: boolean;
    /** A line under the bar, `null` for none. */
    note?: string | null;
  } = $props();

  const bar = $derived(downloadBar(install));
  const valueText = $derived(
    bar === null ? undefined : [bar.percent, bar.size, bar.status].filter((part) => part !== null).join(", "),
  );
</script>

{#if bar !== null || note !== null}
  <div class="download">
    {#if bar !== null}
      <p class="heading">
        <span class="name">{texts.journey.download.name}</span>
        {#if bar.percent !== null}<span class="percent num">{bar.percent}</span>{/if}
      </p>
      <div class="bar">
        <ProgressBar
          label={texts.journey.download.name}
          value={bar.share}
          {valueText}
          still={still || bar.state !== "running"}
        />
      </div>
      <p class="figures">
        {#if bar.size !== null}<span class="num">{bar.size}</span>{/if}
        {#if bar.status !== null}<span class="status num">{bar.status}</span>{/if}
      </p>
    {/if}
    {#if note !== null}
      <p class="note" aria-live="polite">{note}</p>
    {/if}
  </div>
{/if}

<style>
  /* At the foot of the rail, above its own line: the name and the share,
     the theme's bar, then the bytes and the time left. */
  .download {
    margin-top: auto;
    padding-top: var(--space-24);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .heading,
  .figures {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-2) var(--space-12);
    margin: 0;
    font-size: var(--text-caption);
    line-height: var(--leading-list);
  }

  .name {
    color: var(--color-text-soft);
  }

  .percent {
    color: var(--color-text);
  }

  .bar {
    margin-top: var(--space-10);
  }

  .figures {
    margin-top: var(--space-10);
    color: var(--color-text-soft);
  }

  .status {
    color: var(--color-text-muted);
  }

  .note {
    margin: var(--space-16) 0 0;
    font-size: var(--text-caption);
    line-height: var(--leading-list);
    color: var(--color-text-soft);
  }
</style>
