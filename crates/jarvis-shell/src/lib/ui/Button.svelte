<script lang="ts" module>
  /** How strongly the button asks to be pressed. */
  export type ButtonVariant = "primary" | "secondary" | "danger";
  /** `regular` is the mockups' 44 px target; `compact` sits in a list row. */
  export type ButtonSize = "regular" | "compact";
</script>

<script lang="ts">
  // A button of the HUD: primary (cyan, filled), secondary (outlined) or danger
  // (outlined in the error color), with chamfered corners. It holds no state:
  // it shows what it is given and calls `onclick`.
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";


  interface Props extends HTMLButtonAttributes {
    variant?: ButtonVariant;
    size?: ButtonSize;
    children: Snippet;
  }

  let { variant = "secondary", size = "regular", type = "button", children, ...rest }: Props = $props();
</script>

<button {type} class="button {variant} {size}" {...rest}>
  <span class="label">{@render children()}</span>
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
    font-family: var(--font-condensed);
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-button);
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
    clip-path: polygon(
      var(--chamfer-sm) 0,
      100% 0,
      100% calc(100% - var(--chamfer-sm)),
      calc(100% - var(--chamfer-sm)) 100%,
      0 100%,
      0 var(--chamfer-sm)
    );
    transition: background-color var(--duration-switch) var(--ease-fade);
  }

  /* The full screen's and the cards' buttons sit 3 px from their ring (JAR-135). */
  .button:focus-visible {
    outline-offset: 3px;
  }

  .compact {
    min-height: 36px;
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
    background: rgb(var(--color-accent-rgb) / 0.12);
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

  .button:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  /* The onboarding's « Continuer » before the download ends. */
  .button:disabled::before {
    border-color: transparent;
    background: var(--color-line);
  }

  .label {
    display: inline-flex;
    align-items: center;
    gap: var(--space-8);
  }
</style>
