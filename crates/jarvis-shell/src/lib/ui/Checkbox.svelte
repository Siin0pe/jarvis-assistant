<script lang="ts">
  // A checkbox. With text, the text sits on the left and the box on the
  // right, and the whole line toggles it. Without, it is the bare box, named
  // by `label` or by a `<label for={id}>` (a setting row).
  import type { Snippet } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "type" | "children"> {
    checked?: boolean;
    label?: string;
    children?: Snippet;
  }

  let { checked = $bindable(false), label, disabled, children, ...rest }: Props = $props();
</script>

{#if children}
  <label class="checkbox" class:disabled>
    <span>{@render children()}</span>
    <input type="checkbox" aria-label={label} bind:checked {disabled} {...rest} />
  </label>
{:else}
  <input type="checkbox" aria-label={label} bind:checked {disabled} {...rest} />
{/if}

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
    cursor: pointer;
  }

  .checkbox:hover input:not(:disabled),
  input:hover:not(:disabled) {
    outline: var(--stroke-hairline) solid var(--color-line-strong);
    outline-offset: var(--focus-offset);
  }

  /* Focus wins over hover: same outline, the accent. */
  input:focus-visible,
  .checkbox:hover input:focus-visible {
    outline: var(--focus-ring);
  }

  input:disabled,
  .disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }
</style>
