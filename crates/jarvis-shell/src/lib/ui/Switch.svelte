<script lang="ts">
  // An on/off switch: a native checkbox with the `switch` role, so Space
  // toggles it and a screen reader says « on » or « off ». The mockups' 44 × 26
  // track with a 20 px thumb. Named by `label`, or by a `<label for={id}>`
  // around it (a setting row).
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "type" | "role"> {
    checked?: boolean;
    /** The accessible name, when no visible `<label>` names the switch. */
    label?: string;
  }

  let { checked = $bindable(false), label, ...rest }: Props = $props();
</script>

<input type="checkbox" role="switch" class="switch" aria-label={label} bind:checked {...rest} />

<style>
  .switch {
    appearance: none;
    position: relative;
    flex: none;
    width: var(--target-min);
    height: 26px;
    margin: 0;
    border-radius: var(--radius);
    background: var(--color-line);
    cursor: pointer;
    transition: background-color var(--duration-switch) var(--ease-fade);
  }

  .switch::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 20px;
    height: 20px;
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    transition: left var(--duration-switch) var(--ease-out);
  }

  .switch:hover {
    background: var(--color-line-strong);
    box-shadow: inset 0 0 0 var(--stroke-hairline) var(--color-accent);
  }

  .switch:checked {
    background: var(--color-accent);
  }

  .switch:checked::after {
    left: 21px;
  }

  .switch:checked:hover {
    background: var(--color-text);
  }

  .switch:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
