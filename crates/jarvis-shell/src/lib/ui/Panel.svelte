<script lang="ts" module>
  /** Which corners carry a bracket: all four, or the top left and bottom right. */
  export type PanelCorners = "none" | "four" | "two";
  /** `glass` lets the backdrop through (full screen); `solid` covers it (popups). */
  export type PanelGround = "glass" | "solid";
</script>

<script lang="ts">
  // A panel of the HUD: a translucent ground, optional 10 px corner brackets
  // (the full screen's panels, the Office cards) and a title in Saira
  // Condensed cyan. A titled panel is a landmark named by its title.
  import type { Snippet } from "svelte";


  interface Props {
    title?: string;
    /** A heading level that fits the page's outline. */
    level?: 2 | 3;
    corners?: PanelCorners;
    ground?: PanelGround;
    children: Snippet;
  }

  let { title, level = 2, corners = "four", ground = "glass", children }: Props = $props();
  const titleId = $props.id();
</script>

<section class="panel {ground}" aria-labelledby={title ? titleId : undefined}>
  {#if corners !== "none"}
    <span class="corner tl" aria-hidden="true"></span>
    <span class="corner br" aria-hidden="true"></span>
    {#if corners === "four"}
      <span class="corner tr" aria-hidden="true"></span>
      <span class="corner bl" aria-hidden="true"></span>
    {/if}
  {/if}
  {#if title}
    <svelte:element this={`h${level}`} id={titleId} class="title">{title}</svelte:element>
  {/if}
  {@render children()}
</section>

<style>
  .panel {
    position: relative;
    box-sizing: border-box;
    padding: var(--space-18) var(--space-20);
  }

  .glass {
    background: var(--color-panel-glass);
  }

  .solid {
    background: var(--color-scrim);
  }

  .title {
    margin: 0 0 var(--space-14);
    font-family: var(--font-condensed);
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-condensed);
    line-height: var(--leading-title);
    color: var(--color-accent);
  }

  .corner {
    position: absolute;
    width: var(--bracket-size);
    height: var(--bracket-size);
    border: 0 solid var(--color-accent);
    pointer-events: none;
  }

  .tl {
    inset: 0 auto auto 0;
    border-width: var(--stroke-hairline) 0 0 var(--stroke-hairline);
  }

  .tr {
    inset: 0 0 auto auto;
    border-width: var(--stroke-hairline) var(--stroke-hairline) 0 0;
  }

  .bl {
    inset: auto auto 0 0;
    border-width: 0 0 var(--stroke-hairline) var(--stroke-hairline);
  }

  .br {
    inset: auto 0 0 auto;
    border-width: 0 var(--stroke-hairline) var(--stroke-hairline) 0;
  }
</style>
