<script lang="ts">
  // A service's icon, drawn in the stroke of `ui/FunctionIcon.svelte`, never
  // its brand's logo; a server found by a search has the letter it is given,
  // one given by its address a globe.
  // Decorative: the service's name is written beside it.
  let { icon, letter }: { icon: string | null; letter?: string } = $props();

  const GLOBE =
    "M12 3.5a8.5 8.5 0 1 1 0 17a8.5 8.5 0 1 1 0-17M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17";
</script>

<span class="icon">
  {#if icon === null && letter}
    <span class="letter" aria-hidden="true">{letter}</span>
  {:else}
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d={icon ?? GLOBE}></path>
    </svg>
  {/if}
</span>

<style>
  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--space-32);
    height: var(--space-32);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-accent);
  }

  .letter {
    font-weight: var(--weight-semibold);
    text-transform: uppercase;
  }

  svg {
    width: var(--icon-small);
    height: var(--icon-small);
    fill: none;
    stroke: currentColor;
    stroke-width: var(--stroke-icon);
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
