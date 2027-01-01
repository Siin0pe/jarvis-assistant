<script lang="ts">
  // The Activity panel: the steps of the turn shown, as the core
  // named them, with their duration or how they stand, coloured by state:
  // running, waiting for the user's « oui », failed, refused or stopped. A
  // line grows in from nothing, and its right column fades in when it
  // changes, on the store's clock (`motion.ts`). Only shown with a step.
  import Panel from "../../ui/Panel.svelte";
  import { panelTexts } from "../../texts";
  import { seconds } from "../seconds";
  import type { ActivityLine } from "./activity";
  import { lineMotion, statusOpacity } from "./motion";

  let {
    rows,
    earlier,
    later = 0,
    nowMs,
    still,
  }: {
    rows: ActivityLine[];
    earlier: number;
    later?: number;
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

<Panel title={texts.title}>
  {#if earlier > 0}
    <p class="earlier text-caption leading-list">{texts.earlier(earlier)}</p>
  {/if}
  <ol class="rows text-caption leading-list">
    {#each rows as row (row.id)}
      <!-- A line coming in: its height grows from none with its opacity, its text rises 14 px. -->
      {@const motion = lineMotion(row.shownAtMs, nowMs, still)}
      <li
        class={row.state}
        class:moving={motion.moving}
        style:grid-template-rows={motion.moving ? `${motion.opacity}fr` : null}
        style:opacity={motion.moving ? motion.opacity : null}
      >
        <div class="inner" style:transform={motion.moving ? `translateY(${motion.offsetPx}px)` : null}>
          <span class="head">
            <span class="label" lang={row.lang}>{row.label}</span>
            <span class="status num" style:opacity={statusOpacity(row.changedAtMs, nowMs, still)}>{status(row)}</span>
          </span>
        </div>
      </li>
    {/each}
  </ol>
  {#if later > 0}
    <p class="later text-caption leading-list">{texts.later(later)}</p>
  {/if}
</Panel>

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* The space above a line lies inside the part that grows, so a line
     coming in pushes the next ones down smoothly. */
  li + li > .inner::before {
    content: "";
    display: block;
    height: var(--space-8);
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
    white-space: nowrap;
    color: var(--color-text-muted);
  }
  .earlier {
    margin: calc(-1 * var(--space-8)) 0 var(--space-8);
    color: var(--color-text-muted);
  }
  .later {
    margin: var(--space-8) 0 0;
    color: var(--color-text-muted);
  }
  .running,
  .running .status {
    color: var(--color-accent);
  }
  .waiting,
  .waiting .status {
    color: var(--color-warning);
  }
  .failed,
  .failed .status {
    color: var(--color-danger);
  }
  .planned,
  .skipped,
  .refused,
  .stopped {
    color: var(--color-text-muted);
  }
  .refused .label {
    text-decoration: line-through;
  }
</style>
