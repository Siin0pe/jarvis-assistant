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
    /** A command is on its way: the switch reads as disabled but keeps the focus. */
    pending?: boolean;
  }

  let { checked = $bindable(false), label, pending = false, ...rest }: Props = $props();
</script>

<input
  type="checkbox"
  role="switch"
  class="switch"
  aria-label={label}
  aria-disabled={pending || undefined}
  bind:checked
  {...rest}
/>

<style>
  .switch {
    appearance: none;
    position: relative;
    flex: none;
    width: var(--switch-width);
    height: var(--switch-height);
    margin: 0;
    border-radius: var(--radius);
    background: var(--color-line);
    cursor: pointer;
    transition: background-color var(--duration-switch) var(--ease-fade);
  }

  .switch::after {
    content: "";
    position: absolute;
    top: var(--switch-inset);
    left: var(--switch-inset);
    width: var(--control-size);
    height: var(--control-size);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    transition: transform var(--duration-switch) var(--ease-out);
  }

  /*
   * The off track's own ring, in the muted text color (4.5:1 on every surface):
   * the mockup's track alone reads at 1.6:1 in the light theme, under WCAG
   * 1.4.11's 3:1 for a control.
   */
  .switch:not(:checked) {
    box-shadow: inset 0 0 0 var(--stroke-hairline) var(--color-text-muted);
  }

  .switch:not(:disabled):not([aria-disabled="true"]):hover {
    background: var(--color-line-strong);
    box-shadow: inset 0 0 0 var(--stroke-hairline) var(--color-accent);
  }

  .switch:checked {
    background: var(--color-accent);
  }

  .switch:checked::after {
    transform: translateX(calc(var(--switch-width) - var(--control-size) - 2 * var(--switch-inset)));
  }

  .switch:checked:not(:disabled):not([aria-disabled="true"]):hover {
    background: var(--color-text);
  }

  .switch:disabled,
  .switch[aria-disabled="true"] {
    opacity: var(--opacity-disabled);
    cursor: not-allowed;
  }
</style>
