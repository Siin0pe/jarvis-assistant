<script lang="ts" module>
  /** Where the bubble opens from its host, and which edges it keeps. */
  export type TooltipSide = "below-end" | "above" | "above-start" | "above-end" | "left" | "right" | "below";
</script>

<script lang="ts">
  // The HUD's one tooltip. It is the child of its host, which is positioned:
  // it opens while the host is hovered or has the keyboard's focus, stays
  // while the pointer moves onto it (WCAG 1.4.13), and Escape closes it
  // without leaving the screen, until the next hover or focus.
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";

  let {
    side,
    as = "span",
    read = false,
    children,
  }: {
    side: TooltipSide;
    as?: "span" | "dd";
    /** Whether a screen reader reads it: else the host's name already says it. */
    read?: boolean;
    children: Snippet;
  } = $props();

  let dismissed = $state(false);

  const dismissable: Attachment<HTMLElement> = (node) => {
    const host = node.parentElement;
    if (host === null) return;
    const reopen = () => {
      dismissed = false;
    };
    const onkeydown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing || dismissed || !host.matches(":hover, :focus-visible")) return;
      // Heard before the screen's Escape, which reduces to the orb.
      event.preventDefault();
      event.stopPropagation();
      dismissed = true;
    };
    window.addEventListener("keydown", onkeydown, true);
    host.addEventListener("pointerenter", reopen);
    host.addEventListener("focusin", reopen);
    return () => {
      window.removeEventListener("keydown", onkeydown, true);
      host.removeEventListener("pointerenter", reopen);
      host.removeEventListener("focusin", reopen);
    };
  };
</script>

<svelte:element
  this={as}
  class={["tooltip", side]}
  class:read
  class:dismissed
  aria-hidden={read ? undefined : true}
  {@attach dismissable}
>
  {@render children()}
</svelte:element>

<style>
  .tooltip {
    position: absolute;
    z-index: var(--layer-raised);
    margin: 0;
    padding: var(--space-4) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--duration-switch) var(--ease-fade),
      visibility var(--duration-switch);
  }

  /* Transparent rather than hidden: a screen reader still reads it. */
  .read {
    visibility: visible;
    pointer-events: none;
  }

  /* Against the host: the pointer can move onto it. */
  .below {
    top: 100%;
    left: 50%;
    transform: translateX(-50%);
  }

  .below-end {
    top: 100%;
    right: 0;
  }

  .above {
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
  }

  .above-start {
    bottom: 100%;
    left: 0;
  }

  .above-end {
    right: 0;
    bottom: 100%;
  }

  .left {
    top: 50%;
    right: 100%;
    transform: translateY(-50%);
  }

  .right {
    top: 50%;
    left: 100%;
    transform: translateY(-50%);
  }

  :global(:hover) > .tooltip,
  :global(:focus-visible) > .tooltip {
    opacity: 1;
    visibility: visible;
    pointer-events: auto;
  }

  .tooltip.dismissed {
    opacity: 0;
    pointer-events: none;
  }

  .tooltip.dismissed:not(.read) {
    visibility: hidden;
  }

  @media (prefers-reduced-motion: reduce) {
    .tooltip {
      transition: none;
    }
  }
</style>
