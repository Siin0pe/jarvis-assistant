<script lang="ts">
  // A checkbox with its label on the left and the box on the right, as the
  // mockups' settings rows; the whole row toggles it.
  import type { Snippet } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "type" | "children"> {
    checked?: boolean;
    children: Snippet;
  }

  let { checked = $bindable(false), disabled, children, ...rest }: Props = $props();
</script>

<label class="checkbox" class:disabled>
  <span class="text">{@render children()}</span>
  <input type="checkbox" bind:checked {disabled} {...rest} />
</label>

<style>
  .checkbox {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-16);
    min-height: var(--target-min);
    cursor: pointer;
  }

  input {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--color-text);
    cursor: inherit;
  }

  .checkbox:hover input:not(:disabled) {
    outline: var(--stroke-hairline) solid var(--color-line-strong);
    outline-offset: var(--focus-offset);
  }

  /* Focus wins over hover: same outline, the accent. */
  .checkbox input:focus-visible {
    outline: var(--focus-ring);
  }

  .disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }
</style>
