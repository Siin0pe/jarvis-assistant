<script lang="ts">
  // Where the window that adds a connection stands, out of its four steps.
  import { texts } from "../../texts";

  let { step }: { step: 0 | 1 | 2 | 3 } = $props();
</script>

<ol aria-label={texts.connections.dialog.steps}>
  {#each texts.connections.dialog.trail as name, index (name)}
    <li class:past={index < step} class:on={index === step} aria-current={index === step ? "step" : undefined}>
      {name}
    </li>
  {/each}
</ol>

<style>
  ol {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  li {
    padding-top: var(--space-4);
    border-top: var(--stroke-mark) solid var(--color-line-faint);
  }

  .past {
    border-color: var(--color-line);
  }

  .on {
    border-color: var(--color-accent);
    color: var(--color-text);
  }
</style>
