<script lang="ts" module>
  /** One choice of the list. */
  export interface SelectOption<V extends string> {
    value: V;
    label: string;
  }
</script>

<script lang="ts" generics="T extends string">
  // A drop-down list: the native `<select>`, so the keyboard and the system's
  // list work as everywhere else. Named by `label`, or by a `<label for={id}>`.
  import type { HTMLSelectAttributes } from "svelte/elements";


  interface Props extends Omit<HTMLSelectAttributes, "value" | "onchange"> {
    options: readonly SelectOption<T>[];
    value?: T;
    label?: string;
    /** Marks the list invalid; the message itself is shown by its row. */
    invalid?: boolean;
    onchange?: (value: T) => void;
  }

  let { options, value = $bindable(), label, invalid = false, onchange, ...rest }: Props = $props();
</script>

<select
  class="select"
  class:invalid
  aria-label={label}
  aria-invalid={invalid || undefined}
  bind:value
  onchange={() => value !== undefined && onchange?.(value)}
  {...rest}
>
  {#each options as option (option.value)}
    <option value={option.value}>{option.label}</option>
  {/each}
</select>

<style>
  .select {
    min-height: var(--field-min);
    padding: 0 var(--space-12);
    border: var(--stroke-hairline) solid var(--color-line);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: var(--weight-regular) var(--text-small) var(--font-sans);
    cursor: pointer;
  }

  .select:hover {
    border-color: var(--color-accent);
  }

  .invalid,
  .invalid:hover {
    border-color: var(--color-danger);
  }

  .select:disabled {
    color: var(--color-text-muted);
    border-color: var(--color-line-faint);
    cursor: not-allowed;
  }
</style>
