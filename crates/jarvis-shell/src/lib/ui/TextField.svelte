<script lang="ts">
  // A one-line text field (the history's search, a field to fill in): an
  // `<input>` named by `label`, or by a `<label for={id}>` of the screen, with
  // an error message tied to it when `error` is set.
  import type { HTMLInputAttributes } from "svelte/elements";
  import Message from "./Message.svelte";

  interface Props extends Omit<HTMLInputAttributes, "type" | "value"> {
    type?: "text" | "search" | "password";
    value?: string;
    label?: string;
    /** Shows the label above the field; hidden, it still names the field. */
    showLabel?: boolean;
    error?: string;
    /** Marks the field wrong when the message is elsewhere on the screen. */
    invalid?: boolean;
    /** `line` is the main entry's: a hairline under the text, no box. */
    variant?: "box" | "line";
    ref?: HTMLInputElement | HTMLTextAreaElement;
  }

  let {
    type = "text",
    value = $bindable(""),
    label,
    showLabel = false,
    error,
    invalid = false,
    variant = "box",
    ref = $bindable(),
    id: givenId,
    "aria-describedby": describedBy,
    "aria-invalid": ariaInvalid,
    ...rest
  }: Props = $props();
  const ownId = $props.id();
  // A setting row hands its own id and help: they are kept, the error added.
  const id = $derived(givenId ?? ownId);
  const errorId = $derived(`${id}-error`);
  const describers = $derived([describedBy, error ? errorId : undefined].filter(Boolean).join(" ") || undefined);
</script>

<div class="hud-field">
  {#if label !== undefined}
    <label class="hud-field-label" for={id} class:visually-hidden={!showLabel}>{label}</label>
  {/if}
  <input
    {...rest}
    {id}
    {type}
    class="hud-field-box"
    class:line={variant === "line"}
    aria-invalid={error || invalid ? true : ariaInvalid}
    aria-describedby={describers}
    bind:this={ref}
    bind:value
  />
  {#if error}<Message id={errorId} tone="error">{error}</Message>{/if}
</div>
