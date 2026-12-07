<script lang="ts">
  // A slider (the wake word's sensitivity): the native range input, so arrow
  // keys, Page Up/Down, Home and End move it. `valueText` says the value in
  // words when the number alone means little.
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "type" | "value"> {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    label?: string;
    valueText?: string;
  }

  let {
    value = $bindable(0),
    min = 0,
    max = 100,
    step = 1,
    label,
    valueText,
    ...rest
  }: Props = $props();
</script>

<input
  type="range"
  class="slider"
  {min}
  {max}
  {step}
  aria-label={label}
  aria-valuetext={valueText}
  bind:value
  {...rest}
/>

<style>
  .slider {
    width: 160px;
    margin: 0;
    accent-color: var(--color-text);
    cursor: pointer;
  }

  .slider:hover:not(:disabled) {
    accent-color: var(--color-accent);
  }

  .slider:disabled {
    opacity: var(--opacity-disabled);
    cursor: not-allowed;
  }
</style>
