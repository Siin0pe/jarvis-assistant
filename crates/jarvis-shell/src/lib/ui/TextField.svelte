<script lang="ts">
  // A one-line text field (the history's search, a field to fill in): a
  // labelled `<input>`, with an error message tied to it when `error` is set.
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "type" | "value"> {
    type?: "text" | "search" | "password";
    value?: string;
    label: string;
    /** Shows the label above the field; hidden, it still names the field. */
    showLabel?: boolean;
    error?: string;
    /** Marks the field wrong when the message is elsewhere on the screen. */
    invalid?: boolean;
  }

  let {
    type = "text",
    value = $bindable(""),
    label,
    showLabel = false,
    error,
    invalid = false,
    id: givenId,
    "aria-describedby": describedBy,
    ...rest
  }: Props = $props();
  const ownId = $props.id();
  // A setting row hands its own id and help: they are kept, the error added.
  const id = $derived(givenId ?? ownId);
  const errorId = $derived(`${id}-error`);
  const describers = $derived([describedBy, error ? errorId : undefined].filter(Boolean).join(" ") || undefined);
</script>

<div class="field">
  <label for={id} class:visually-hidden={!showLabel}>{label}</label>
  <input {...rest} {id} {type} aria-invalid={error || invalid ? true : undefined} aria-describedby={describers} bind:value />
  {#if error}<p id={errorId} class="error">{error}</p>{/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  label {
    font-size: var(--text-small);
    color: var(--color-text-soft);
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

  input[aria-invalid="true"] {
    border-color: var(--color-danger);
  }

  input:disabled {
    color: var(--color-text-muted);
    background: var(--color-surface);
    cursor: not-allowed;
  }

  .error {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
