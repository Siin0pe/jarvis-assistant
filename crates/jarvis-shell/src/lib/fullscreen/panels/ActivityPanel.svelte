<script lang="ts">
  // The Activity panel: the steps of the turn shown, as the core
  // named them, with their duration, the one waiting for the user's « oui »
  // in amber, a failure in red. Calls of one same tool in a row share a box
  // that lists each call and grows with the next. A line grows in from
  // nothing, and its right column fades in when it changes, on the store's
  // clock (`motion.ts`). Only shown when there is a step.
  import type { Snippet } from "svelte";
  import Panel from "../../ui/Panel.svelte";
  import { panelTexts } from "../../texts";
  import { seconds } from "../seconds";
  import type { ActivityLine, ActivityRow } from "./activity";
  import { lineMotion, statusOpacity } from "./motion";

  let {
    rows,
    earlier,
    nowMs,
    still,
  }: {
    rows: ActivityRow[];
    earlier: number;
    /** The store's clock, for the lines' motion. */
    nowMs: number;
    /** No motion (ENF-07). */
    still: boolean;
  } = $props();

  const texts = panelTexts.activity;

  function status(line: ActivityLine): string {
    if (line.state === "done") return line.durationMs === null ? "" : seconds(line.durationMs);
    if (line.state === "running" && line.progress !== null) return texts.progress(line.progress.done, line.progress.total);
    return texts.state[line.state];
  }
</script>

{#snippet head(line: ActivityLine)}
  <span class="head"><span class="label" lang={line.lang}>{line.label}</span><span class="status num" style:opacity={statusOpacity(line.changedAtMs, nowMs, still)}>{status(line)}</span></span>
{/snippet}

<!-- A line coming in: its height grows from none with its opacity, its text rises 14 px. -->
{#snippet growing(shownAtMs: number | null, className: string, content: Snippet)}
  {@const motion = lineMotion(shownAtMs, nowMs, still)}
  <li
    class={className}
    class:moving={motion.moving}
    style:grid-template-rows={motion.moving ? `${motion.opacity}fr` : null}
    style:opacity={motion.moving ? motion.opacity : null}
  >
    <div class="inner" style:transform={motion.moving ? `translateY(${motion.offsetPx}px)` : null}>
      {@render content()}
    </div>
  </li>
{/snippet}

<Panel title={texts.title}>
  {#if earlier > 0}
    <p class="earlier">{texts.earlier(earlier)}</p>
  {/if}
  <ol class="rows text-small">
    {#each rows as row (row.id)}
      {#snippet box()}
        {@render head(row)}
        {#if row.steps.length > 0}
          <ol class="steps">
            {#if row.earlier > 0}
              <li class="earlier-steps">{texts.earlier(row.earlier)}</li>
            {/if}
            {#each row.steps as step (step.id)}
              {#snippet call()}{@render head(step)}{/snippet}
              {@render growing(step.shownAtMs, step.state, call)}
            {/each}
          </ol>
        {/if}
      {/snippet}
      {@render growing(row.shownAtMs, `row ${row.state}`, box)}
    {/each}
  </ol>
</Panel>

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* The space above a line lies inside the part that grows, so a line
     coming in pushes the next ones down smoothly. */
  .rows > li + li > .inner::before {
    content: "";
    display: block;
    height: var(--space-12);
  }
  .steps {
    margin-top: var(--space-4);
    padding-left: var(--space-12);
    border-left: var(--stroke-hairline) solid var(--color-line);
    font-size: var(--text-micro);
  }
  .steps > li + li > .inner::before {
    content: "";
    display: block;
    height: var(--space-4);
  }
  .steps .label {
    color: var(--color-text-muted);
  }
  .moving {
    display: grid;
  }
  /* Saira's glyphs run under its leading: the clip leaves them room. */
  .moving > .inner {
    min-height: 0;
    overflow: clip;
    overflow-clip-margin: var(--space-4);
  }
  .head {
    display: flex;
    justify-content: space-between;
    gap: var(--space-12);
  }
  .label {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .status {
    flex: none;
    color: var(--color-text-muted);
  }
  .earlier,
  .earlier-steps {
    font-size: var(--text-micro);
    color: var(--color-text-muted);
  }
  .earlier {
    margin: calc(var(--space-4) - var(--space-12)) 0 var(--space-12);
  }
  .earlier-steps {
    margin-bottom: var(--space-4);
  }
  /* The mockup's amber line: the step waits for « oui ». */
  .waiting > .inner > .head,
  .waiting > .inner > .head .status {
    color: var(--color-warning);
  }
  .failed > .inner > .head .label,
  .failed > .inner > .head .status {
    color: var(--color-danger);
  }
  .planned > .inner > .head .label,
  .skipped > .inner > .head .label,
  .refused > .inner > .head .label,
  .stopped > .inner > .head .label {
    color: var(--color-text-muted);
  }
  .refused > .inner > .head .label {
    text-decoration: line-through;
  }
</style>
