<script lang="ts">
  // A one-line text field (the history's search, a field to fill in): a
  // labelled `<input>`, with an error message tied to it when `error` is set.
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "type" | "value"> {
    type?: "text" | "search";
    value?: string;
    label: string;
    /** Shows the label above the field; hidden, it still names the field. */
    showLabel?: boolean;
    error?: string;
  }

  let { type = "text", value = $bindable(""), label, showLabel = false, error, ...rest }: Props = $props();
  const id = $props.id();
</script>

<div class="field">
  <label for={id} class:hidden={!showLabel}>{label}</label>
  <input
    {id}
    {type}
    class:invalid={Boolean(error)}
    aria-invalid={error ? true : undefined}
    aria-describedby={error ? `${id}-error` : undefined}
    bind:value
    {...rest}
  />
  {#if error}<p id="{id}-error" class="error">{error}</p>{/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  label {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  /* Read by a screen reader, not shown (the search field's placeholder says it). */
  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  input {
    box-sizing: border-box;
    min-height: var(--target-min);
    padding: 0 var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: var(--weight-regular) var(--text-body) var(--font-sans);
  }

  input::placeholder {
    color: var(--color-text-muted);
    opacity: 1;
  }

  input:hover {
    border-color: var(--color-line-strong);
  }

  .invalid,
  .invalid:hover {
    border-color: var(--color-danger);
  }

  input:disabled {
    color: var(--color-text-muted);
    background: var(--color-surface);
    cursor: not-allowed;
  }

  .error {
    margin: 0;
    font-size: var(--text-caption);
    color: var(--color-danger);
  }
</style>
