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
  <ol class="text-caption">
    {#each listed.rows as source (`${source.site}\u0000${source.title}`)}
      {@const motion = lineMotion(source.shownAtMs, nowMs, still)}
      <li
        class:moving={motion.moving}
        style:grid-template-rows={motion.moving ? `${motion.opacity}fr` : null}
        style:opacity={motion.moving ? motion.opacity : null}
      >
        <div class="inner" style:transform={motion.moving ? `translateY(${motion.offsetPx}px)` : null}>
          {source.title}
          <span class="site">{source.site}</span>
        </div>
      </li>
    {/each}
  </ol>
  {#if listed.more > 0}
    <p class="more text-caption">{texts.more(listed.more)}</p>
  {/if}
</Panel>

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    line-height: var(--leading-list);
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
  .more {
    margin: var(--space-8) 0 0;
    line-height: var(--leading-list);
  }
  .site,
  .more {
    display: block;
    color: var(--color-text-muted);
  }
</style>
