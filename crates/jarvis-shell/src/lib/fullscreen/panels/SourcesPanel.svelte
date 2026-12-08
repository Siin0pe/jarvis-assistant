<script lang="ts">
  // The Sources panel (JAR-144), « Recherche web » in the mockup: the pages
  // read for the answer, each with its site. Only shown when there is one.
  import Panel from "../../ui/Panel.svelte";
  import { panelTexts } from "../../texts";
  import { listedSources, type Source } from "./sources";

  let { sources }: { sources: Source[] } = $props();

  const texts = panelTexts.sources;
  const listed = $derived(listedSources(sources));
</script>

<Panel title={texts.title}>
  <p class="caption text-caption">{texts.caption(sources.length)}</p>
  <ol class="panel-list text-small">
    {#each listed.rows as source, i (i)}
      <li>
        {source.title}
        <span class="site">{source.site}</span>
      </li>
    {/each}
  </ol>
  {#if listed.more > 0}
    <p class="site">{texts.more(listed.more)}</p>
  {/if}
</Panel>

<style>
  /* The mockup sets the caption 2 px under the title, the list 14 px under it. */
  .caption {
    margin: calc(var(--space-2) - var(--space-14)) 0 var(--space-14);
  }
  /* A name may be a whole address, with no space to break at. */
  li {
    overflow-wrap: anywhere;
  }
  .site {
    display: block;
    font-size: var(--text-micro);
    color: var(--color-text-muted);
  }
</style>
