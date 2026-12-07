<script lang="ts">
  // The Activity panel (JAR-144): the steps of the turn shown, as the core
  // named them, with their duration, the one waiting for the user's « oui »
  // in amber, a failure in red. Only shown when there is a step.
  import Panel from "../../ui/Panel.svelte";
  import { panelTexts } from "../../texts";
  import { seconds, type ActivityRow } from "./activity";

  let { rows, earlier }: { rows: ActivityRow[]; earlier: number } = $props();

  const texts = panelTexts.activity;

  function status(row: ActivityRow): string {
    if (row.state === "done") return row.durationMs === null ? "" : seconds(row.durationMs);
    if (row.state === "running" && row.progress !== null) return texts.progress(row.progress.done, row.progress.total);
    return texts.state[row.state];
  }
</script>

<Panel title={texts.title}>
  {#if earlier > 0}
    <p class="earlier">{texts.earlier(earlier)}</p>
  {/if}
  <ol>
    {#each rows as row (row.id)}
      <li class={row.state}>
        <span class="label">{row.label}</span>
        <span class="status num">{status(row)}</span>
      </li>
    {/each}
  </ol>
</Panel>

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    font-size: var(--text-small);
    line-height: var(--leading-list);
  }
  li {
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
  .earlier {
    margin: calc(var(--space-6) - var(--space-14)) 0 var(--space-12);
    font-size: var(--text-micro);
    color: var(--color-text-muted);
  }
  /* The mockup's amber line: the step waits for « oui ». */
  .waiting,
  .waiting .status {
    color: var(--color-warning);
  }
  .failed .label,
  .failed .status {
    color: var(--color-danger);
  }
  .planned .label,
  .skipped .label,
  .refused .label,
  .stopped .label {
    color: var(--color-text-muted);
  }
  .refused .label {
    text-decoration: line-through;
  }
</style>
