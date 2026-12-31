<script lang="ts">
  // A panel of the HUD: the glass frame with its corner brackets, or an opaque
  // line frame, and a title in Saira Condensed cyan. A titled panel is a
  // landmark named by its title.
  import type { Snippet } from "svelte";

  interface Props {
    title?: string;
    /** A heading level that fits the page's outline. */
    level?: 2 | 3;
    /** `line` where the panel is not one of the glass panels of the full screen. */
    look?: "glass" | "line";
    children: Snippet;
  }

  let { title, level = 2, look = "glass", children }: Props = $props();
  const titleId = $props.id();
</script>

<section
  class={["panel", look === "glass" ? "frame-glass bracketed" : "frame-line"]}
  aria-labelledby={title ? titleId : undefined}
>
  {#if title}
    <svelte:element this={`h${level}`} id={titleId} class="title text-section">{title}</svelte:element>
  {/if}
  <div class="content">
    {@render children()}
  </div>
</section>

<style>
  .panel {
    position: relative;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    padding: var(--space-12) var(--space-16);
  }

  /* Scrolls under the title when the panel's room is capped. Its clip leaves
     room for a focus ring, and above for a line pulled up into the title's
     gap. */
  .content {
    min-height: 0;
    overflow: hidden auto;
    margin: calc(-1 * var(--space-8)) calc(-1 * var(--space-4)) calc(-1 * var(--space-4));
    padding: var(--space-8) var(--space-4) var(--space-4);
  }

  .title {
    margin: 0 0 var(--space-12);
    line-height: var(--leading-title);
  }
</style>
