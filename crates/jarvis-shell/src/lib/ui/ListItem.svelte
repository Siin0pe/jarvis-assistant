<script lang="ts">
  // One line of a list or of a menu: a side navigation's entry, a
  // conversation, a step, a voice, a menu item. The chosen line is filled and
  // announced by what the caller sets: `aria-current` for the place one is
  // at, `aria-pressed` for a choice. It holds no state.
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    children: Snippet;
    /** Puts its parts one under the other. */
    stack?: boolean;
    /** Draws no ground: the row that holds it does. */
    bare?: boolean;
    /** The element, for a caller that moves the focus to it. */
    ref?: HTMLButtonElement;
  }

  let { children, stack = false, bare = false, ref = $bindable(), class: extra, ...rest }: Props = $props();
  const chosen = $derived(
    (rest["aria-current"] !== undefined && rest["aria-current"] !== "false" && rest["aria-current"] !== false) ||
      rest["aria-pressed"] === true ||
      rest["aria-pressed"] === "true",
  );
</script>

<button
  bind:this={ref}
  type="button"
  class={["list-item text-body", { stack, bare, "weight-medium": chosen }, extra]}
  {...rest}>
  {@render children()}
</button>

<style>
  .list-item {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    width: 100%;
    min-height: var(--target-compact);
    padding: var(--space-4) var(--space-12);
    border: 0;
    background: transparent;
    color: var(--color-text);
    text-align: left;
    cursor: pointer;
  }

  .stack {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
    padding-block: var(--space-8);
  }

  .list-item:hover:where(:not(:disabled, [aria-disabled="true"])),
  .list-item:focus-visible {
    background: var(--color-accent-fill);
  }

  .list-item[aria-current]:not([aria-current="false"]),
  .list-item[aria-pressed="true"] {
    background: var(--color-surface-raised);
  }

  .list-item.bare {
    background: transparent;
  }

  .list-item:disabled,
  .list-item[aria-disabled="true"] {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }
</style>
