<script lang="ts">
  // The HUD's one icon button: a target of 40 px around an 18 px icon, or
  // 32 around 14 when small (a close cross), named for a screen reader by
  // `label` and, with `tip`, in a tooltip. The accent, dimmed at rest and lit
  // on hover, focus or while pressed or expanded (ENF-07: 3:1 at rest, 4.5:1
  // lit; `contrast.test.mjs`). A toggle gives `pressed`.
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import Tooltip, { type TooltipSide } from "./Tooltip.svelte";

  type Drawing = { icon: IconName; children?: never } | { children: Snippet; icon?: never };

  let {
    label,
    icon,
    children,
    size = "default",
    tip,
    tipText = label,
    pressed,
    warning = false,
    danger = false,
    lit = false,
    mark = false,
    class: className,
    ...rest
  }: Omit<HTMLButtonAttributes, "children" | "aria-label" | "aria-pressed" | "type"> &
    Drawing & {
      label: string;
      size?: "default" | "small";
      /** The side its tooltip opens on; none without it. */
      tip?: TooltipSide;
      /** What the tooltip says when it is not the name: a toggle's next press. */
      tipText?: string;
      /** A toggle's state; leave out for a button that does not switch. Its
          `label` then stays the same, pressed or not. */
      pressed?: boolean;
      /** Lit in the warning colour: what it switched off stays off. */
      warning?: boolean;
      /** Lit in the danger colour: a press stops something. */
      danger?: boolean;
      /** Lit without being a toggle: its name changes with what it does. */
      lit?: boolean;
      /** `StatusBadge`'s still square, by the icon's top right. */
      mark?: boolean;
    } = $props();
</script>

<button {...rest} type="button" class={["action", size, className]} class:warning class:danger class:lit aria-label={label} aria-pressed={pressed}>
  <span class="glyph">
    {#if children !== undefined}{@render children()}{:else if icon !== undefined}<Icon name={icon} />{/if}
  </span>
  {#if mark}<span class="mark" aria-hidden="true"></span>{/if}
  {#if tip !== undefined}<Tooltip side={tip}>{tipText}</Tooltip>{/if}
</button>

<style>
  .action {
    position: relative;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--target-min);
    height: var(--target-min);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-accent-rest);
    cursor: pointer;
    transition: color var(--duration-switch) var(--ease-fade);
  }

  .glyph {
    display: grid;
    place-items: center;
    width: var(--icon);
    height: var(--icon);
  }

  .action:hover,
  .action:focus-visible,
  .action[aria-expanded="true"],
  .action[aria-pressed="true"],
  .action.lit {
    color: var(--color-accent);
  }

  .action.small {
    width: var(--target-compact);
    height: var(--target-compact);
    color: var(--color-text-muted);
  }

  .action.small:hover,
  .action.small:focus-visible {
    color: var(--color-text);
  }

  .small .glyph {
    width: var(--icon-small);
    height: var(--icon-small);
  }

  .action.warning,
  .action.warning:hover,
  .action.warning:focus-visible {
    color: var(--color-warning);
  }

  .action.danger,
  .action.danger:hover,
  .action.danger:focus-visible {
    color: var(--color-danger);
  }

  .action[aria-disabled="true"] {
    cursor: not-allowed;
  }

  /* The drawing dims, not the tooltip nor the focus ring. */
  .action[aria-disabled="true"] .glyph,
  .action[aria-disabled="true"] .mark {
    opacity: var(--opacity-disabled);
  }

  /* The ring is a box on the target, not on the drawing, and whole inside it. */
  .action:focus-visible {
    outline: var(--focus-ring);
    outline-offset: calc(-1 * var(--focus-offset));
  }

  .mark {
    position: absolute;
    top: var(--space-8);
    right: var(--space-8);
    width: var(--size-mark);
    height: var(--size-mark);
    background: var(--color-accent);
  }
</style>
