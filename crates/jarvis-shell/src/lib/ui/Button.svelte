<script lang="ts" module>
  /** How strongly the button asks to be pressed. */
  export type ButtonVariant = "primary" | "secondary" | "danger" | "warning";
  /** `regular` is the mockups' 44 px target; `compact` sits in a list row. */
  export type ButtonSize = "regular" | "compact";
</script>

<script lang="ts">
  // A button of the HUD: primary (cyan, filled), secondary (outlined) or danger
  // (outlined in the error color), with chamfered corners. It holds no state:
  // it shows what it is given and calls `onclick`. Its face is the condensed
  // one; a frame that sets `--button-font` and `--button-tracking` gives every
  // button inside it another.
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";


  interface Props extends HTMLButtonAttributes {
    variant?: ButtonVariant;
    size?: ButtonSize;
    children: Snippet;
    /** The element, for a caller that moves the focus to it. */
    ref?: HTMLButtonElement;
  }

  let {
    variant = "secondary",
    size = "regular",
    type = "button",
    children,
    ref = $bindable(),
    ...rest
  }: Props = $props();
</script>

<button bind:this={ref} {type} class="button {variant} {size}" {...rest}>
  {@render children()}
</button>

<style>
  /*
   * The chamfer is drawn by `::before`, not by a clip-path on the button: a
   * clip-path would also cut the focus outline (WCAG 2.4.7).
   */
  .button {
    position: relative;
    isolation: isolate;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: var(--target-min);
    padding: 0 var(--space-16);
    border: 0;
    background: transparent;
    color: var(--color-text);
    font-family: var(--button-font, var(--font-condensed));
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
    letter-spacing: var(--button-tracking, var(--tracking-button));
    white-space: nowrap;
    cursor: pointer;
  }

  .button::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    border: var(--stroke-hairline) solid var(--color-line-strong);
    background: transparent;
    clip-path: var(--clip-chamfer-sm);
    transition: background-color var(--duration-switch) var(--ease-fade);
  }

  .button:focus-visible {
    outline-offset: var(--focus-offset-chamfer);
  }

  .compact {
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    font-size: var(--text-small);
  }

  .primary {
    color: var(--color-on-accent);
    font-weight: var(--weight-semibold);
  }

  .primary::before {
    border-color: transparent;
    background: var(--color-accent);
  }

  .primary:hover::before {
    background: var(--color-text);
  }

  .secondary:hover::before {
    background: var(--color-accent-fill);
  }

  .danger {
    color: var(--color-danger);
  }

  .danger::before {
    border-color: var(--color-danger-line);
  }

  .danger:hover::before {
    background: var(--color-danger-fill);
  }

  /* The mockup's amber action, « Tout effacer ». */
  .warning {
    color: var(--color-warning);
  }

  .warning::before {
    border-color: var(--color-warning);
  }

  .warning:hover::before {
    background: color-mix(in srgb, var(--color-warning) 12%, transparent);
  }

  .button:disabled,
  .button[aria-disabled="true"] {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  /* The onboarding's « Continuer » before the download ends. */
  .button:disabled::before,
  .button[aria-disabled="true"]::before {
    border-color: transparent;
    background: var(--color-line);
  }
</style>
