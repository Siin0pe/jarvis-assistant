<script lang="ts">
  // A tab or chip: the full screen's shortcuts to the features. A link when it
  // has an `href`, a button otherwise. The selected one is filled and
  // chamfered, and says so to a screen reader (`aria-current`, `aria-pressed`).
  import type { Snippet } from "svelte";

  interface Props {
    href?: string;
    selected?: boolean;
    disabled?: boolean;
    onclick?: () => void;
    children: Snippet;
  }

  let { href, selected = false, disabled = false, onclick, children }: Props = $props();
</script>

{#if href && !disabled}
  <a class="chip" class:selected {href} aria-current={selected ? "page" : undefined} {onclick}>{@render children()}</a>
{:else}
  <button type="button" class="chip" class:selected {disabled} aria-pressed={selected} {onclick}>
    {@render children()}
  </button>
{/if}

<style>
  .chip {
    position: relative;
    isolation: isolate;
    display: inline-flex;
    align-items: center;
    min-height: var(--target-compact);
    box-sizing: border-box;
    padding: 0 var(--space-14);
    border: 0;
    background: transparent;
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-condensed);
    text-decoration: none;
    cursor: pointer;
  }

  /* Drawn by `::before` so the focus outline is not clipped (see Button). */
  .chip::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    border: var(--stroke-hairline) solid var(--color-line-strong);
  }

  .chip:focus-visible {
    outline-offset: var(--focus-offset-chamfer);
  }

  .chip:hover::before {
    background: var(--color-accent-fill);
  }

  .selected {
    color: var(--color-on-accent);
  }

  .selected::before,
  .selected:hover::before {
    border-color: transparent;
    background: var(--color-accent);
    clip-path: var(--clip-chamfer-sm);
  }

  .chip:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  .chip:disabled::before {
    border-color: var(--color-line-faint);
    background: transparent;
  }

  /* Still the selected one, greyed: filled and chamfered as the disabled button. */
  .selected:disabled::before {
    border-color: transparent;
    background: var(--color-line);
    clip-path: var(--clip-chamfer-sm);
  }
</style>
