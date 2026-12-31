<script lang="ts">
  // The Sources panel, « Recherche web » in the mockup: the pages
  // read for the answer, each with its site. A page grows in from nothing
  // as its result comes, on the store's clock (`motion.ts`). Only shown
  // when there is one.
  import Panel from "../../ui/Panel.svelte";
  import { panelTexts } from "../../texts";
  import { lineMotion } from "./motion";
  import { listedSources, type Source } from "./sources";

  let {
    sources,
    nowMs,
    still,
  }: {
    sources: Source[];
    /** The store's clock, for the pages' motion. */
    nowMs: number;
    /** No motion (ENF-07). */
    still: boolean;
  } = $props();

  const texts = panelTexts.sources;
  const listed = $derived(listedSources(sources));
</script>

<Panel title={texts.title}>
  <p class="caption text-caption">{texts.caption(sources.length)}</p>
  <ol class="text-body">
    {#each listed.rows as source (`${source.site}\u0000${source.title}`)}
      {@const motion = lineMotion(source.shownAtMs, nowMs, still)}
      <li
        class:moving={motion.moving}
        style:grid-template-rows={motion.moving ? `${motion.opacity}fr` : null}
        style:opacity={motion.moving ? motion.opacity : null}
      >
        <div class="inner" style:transform={motion.moving ? `translateY(${motion.offsetPx}px)` : null}>
          {source.title}
          <span class="site text-caption">{source.site}</span>
        </div>
      </li>
    {/each}
  </ol>
  {#if listed.more > 0}
    <p class="site text-caption">{texts.more(listed.more)}</p>
  {/if}
</Panel>

<style>
  /* The mockup sets the caption 2 px under the title, the list 14 px under it. */
  .caption {
    margin: calc(var(--space-4) - var(--space-12)) 0 var(--space-12);
    color: var(--color-text-muted);
  }
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* The 8 px between pages lies inside the part that grows. */
  li + li > .inner::before {
    content: "";
    display: block;
    height: var(--space-8);
  }
  .moving {
    display: grid;
  }
  /* Saira's glyphs run under its leading: the clip leaves them room. */
  .moving > .inner {
    min-height: 0;
    overflow: clip;
    overflow-clip-margin: var(--space-4);
  }
  /* A name may be a whole address, with no space to break at. */
  li {
    overflow-wrap: anywhere;
  }
  .site {
    display: block;
    color: var(--color-text-muted);
  }
</style>
