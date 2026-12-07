<script lang="ts">
  // The Sources panel (JAR-144), « Recherche web » in the mockup: the pages
  // read for the answer, each with its site. Only shown when there is one.
  import Panel from "../../ui/Panel.svelte";
  import { panelTexts } from "../../texts";
  import type { Source } from "./sources";

  let { sources }: { sources: Source[] } = $props();

  const texts = panelTexts.sources;
</script>

<Panel title={texts.title}>
  <p class="caption">{texts.caption(sources.length)}</p>
  <ol>
    {#each sources as source, i (i)}
      <li>
        {source.title}
        <span class="site">{source.site}</span>
      </li>
    {/each}
  </ol>
</Panel>

<style>
  /* The mockup sets the caption 2 px under the title, the list 14 px under it. */
  .caption {
    margin: calc(var(--space-2) - var(--space-14)) 0 var(--space-14);
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    font-size: var(--text-small);
    line-height: var(--leading-list);
  }
  .site {
    display: block;
    font-size: var(--text-micro);
    color: var(--color-text-muted);
  }
</style>
