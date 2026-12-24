<script lang="ts">
  // What went wrong, or what to check, and what to do about it.
  let { title, advice = null, warning = false }: { title: string; advice?: string | null; warning?: boolean } =
    $props();
</script>

<div role="alert" class:warning>
  <p class="title">{title}</p>
  {#if advice !== null}
    <p>{advice}</p>
  {/if}
</div>

<style>
  div {
    padding: var(--space-12) var(--space-14);
    border: var(--stroke-hairline) solid var(--color-danger);
    background: var(--color-danger-fill);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .title {
    font-weight: var(--weight-semibold);
    color: var(--color-danger);
  }

  .warning {
    border-color: var(--color-warning);
    background: color-mix(in srgb, var(--color-warning) 12%, transparent);
  }

  .warning .title {
    color: var(--color-warning);
  }
</style>
