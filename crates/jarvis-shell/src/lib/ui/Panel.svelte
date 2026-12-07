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
  import Corners from "./Corners.svelte";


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
    <Corners count={corners} />
  {/if}
  {#if title}
    <svelte:element this={`h${level}`} id={titleId} class="title text-section">{title}</svelte:element>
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

  /* A panel's list (the full screen's Sources and Activity): no bullets,
     12 px between items. */
  .panel :global(.panel-list) {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  .title {
    margin: 0 0 var(--space-14);
    line-height: var(--leading-title);
  }
</style>
