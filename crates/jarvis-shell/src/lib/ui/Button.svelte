<script lang="ts" module>
  /** How strongly the button asks to be pressed. */
  export type ButtonVariant = "primary" | "secondary" | "quiet" | "link" | "danger" | "warning";
  /** `compact` is the button of a screen; `regular` is the large one of an answer to give. */
  export type ButtonSize = "regular" | "compact";
</script>

<script lang="ts">
  // A button of the HUD: primary (cyan, filled), secondary (outlined) or danger
  // (outlined in the error colour), with chamfered corners; quiet is a word in
  // the accent, with no outline; link is a word of the text around it, in its
  // face and colour. It holds no state:
  // it shows what it is given and calls `onclick`. Its face is the condensed
  // one.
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
    size = "compact",
    type = "button",
    children,
    ref = $bindable(),
    class: extra,
    ...rest
  }: Props = $props();
</script>

<button
  bind:this={ref}
  {type}
  class={[
    "button",
    variant,
    size,
    variant === "quiet" ? "text-caption" : variant === "link" ? "" : "text-body weight-medium leading-title",
    { "weight-semibold": variant === "primary" },
    extra,
  ]}
  {...rest}
>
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
    font-family: var(--font-condensed);
    letter-spacing: var(--tracking-button);
    white-space: nowrap;
    cursor: pointer;
  }

  .button::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: var(--layer-under);
    border: var(--stroke-hairline) solid var(--button-edge, var(--color-line-strong));
    background: transparent;
    clip-path: var(--clip-chamfer-sm);
    transition: background-color var(--duration-switch) var(--ease-fade);
  }

  .button::after {
    content: "";
    position: absolute;
    inset: 0;
    z-index: var(--layer-under);
    background: var(--button-edge, var(--color-line-strong));
    clip-path: var(--clip-chamfer-edge-sm);
  }

  @media (forced-colors: active) {
    .button::after {
      forced-color-adjust: none;
      background: ButtonText;
    }
  }

  .button:focus-visible {
    outline-offset: var(--focus-offset-chamfer);
  }

  .compact {
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
  }

  .quiet {
    min-width: var(--target-inline);
    min-height: var(--target-inline);
    padding: 0;
    color: var(--color-accent);
    font-family: var(--font-sans);
    letter-spacing: normal;
  }

  .quiet::before,
  .quiet::after {
    display: none;
  }

  .quiet:hover:not(:disabled, [aria-disabled="true"]) {
    text-decoration: underline;
  }

  .link {
    min-height: 0;
    padding: 0;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
  }

  .link::before,
  .link::after {
    display: none;
  }

  .link:hover {
    color: var(--color-text);
  }

  .primary {
    color: var(--color-on-accent);
    --button-edge: transparent;
  }

  .primary::before {
    background: var(--color-accent);
  }

  .primary:hover::before {
    background: var(--color-text);
  }

  .secondary:hover::before {
    background: var(--color-accent-fill);
  }

  .danger {
    --button-edge: var(--color-danger-line);
    color: var(--color-danger);
  }

  .danger:hover::before {
    background: var(--color-danger-fill);
  }

  /* The mockup's amber action, « Tout effacer ». */
  .warning {
    --button-edge: var(--color-warning);
    color: var(--color-warning);
  }

  .warning:hover::before {
    background: var(--color-warning-fill);
  }

  .button:disabled,
  .button[aria-disabled="true"] {
    --button-edge: transparent;
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  /* A disabled button: no outline, a flat face. */
  .button:disabled::before,
  .button[aria-disabled="true"]::before {
    background: var(--color-line);
  }
</style>
