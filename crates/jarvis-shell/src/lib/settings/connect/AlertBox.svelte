<script lang="ts">
  // What went wrong, and what to do about it.
  let { title, advice = null }: { title: string; advice?: string | null } = $props();
</script>

<div role="alert">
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
</style>
