<script lang="ts">
  // A text field of several lines, with the look of `TextField`: a
  // `<textarea>` named by `label`.
  import type { HTMLTextareaAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLTextareaAttributes, "value"> {
    value?: string;
    label: string;
    /** Shows the label above the field; hidden, it still names the field. */
    showLabel?: boolean;
    /** `line` is the main entry's: a hairline under the text, no box. */
    variant?: "box" | "line";
    ref?: HTMLInputElement | HTMLTextAreaElement;
  }

  let {
    value = $bindable(""),
    label,
    showLabel = false,
    variant = "box",
    ref = $bindable(),
    id: givenId,
    ...rest
  }: Props = $props();
  const ownId = $props.id();
  const id = $derived(givenId ?? ownId);
</script>

<div class="hud-field">
  <label class="hud-field-label" for={id} class:visually-hidden={!showLabel}>{label}</label>
  <textarea {...rest} {id} class="hud-field-box" class:line={variant === "line"} bind:this={ref} bind:value></textarea>
</div>

<style>
  textarea {
    min-height: var(--area-min);
    line-height: var(--leading-body);
    resize: vertical;
  }

  textarea.line {
    min-height: var(--target-min);
    max-height: 25vh;
    resize: none;
  }
</style>
