<script lang="ts">
  // The reduced window's orb as a button: a round face that holds the orb's
  // drawing. It holds no state.
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    children: Snippet;
    /** The element, for a caller that moves the focus to it. */
    ref?: HTMLButtonElement;
  }

  let { children, ref = $bindable(), ...rest }: Props = $props();
</script>

<button bind:this={ref} type="button" class="orb" {...rest}>
  {@render children()}
</button>

<style>
  .orb {
    flex: none;
    width: var(--size-orb-button);
    height: var(--size-orb-button);
    padding: 0;
    display: grid;
    place-items: center;
    border-radius: 50%;
    border: var(--stroke-hairline) solid var(--color-line);
    background: radial-gradient(circle, var(--color-surface-raised), var(--color-bg) 70%);
    cursor: pointer;
  }

  .orb:hover {
    border-color: var(--color-accent);
  }

  .orb:focus-visible {
    outline-offset: 0;
  }
</style>
