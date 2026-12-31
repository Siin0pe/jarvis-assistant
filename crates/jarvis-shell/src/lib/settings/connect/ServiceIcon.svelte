<script lang="ts">
  // A service's icon, drawn by `ui/Icon.svelte`, never
  // its brand's logo; a server found by a search has the letter it is given,
  // one given by its address a globe.
  // Decorative: the service's name is written beside it.
  import Icon from "../../ui/Icon.svelte";

  let { icon, letter }: { icon: string | null; letter?: string } = $props();
</script>

<span class="icon">
  {#if icon === null && letter}
    <span class="letter" aria-hidden="true">{letter}</span>
  {:else}
    <span class="drawing">
      {#if icon === null}<Icon name="globe" />{:else}<Icon path={icon} />{/if}
    </span>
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

  .drawing {
    width: var(--icon-small);
    height: var(--icon-small);
  }
</style>
