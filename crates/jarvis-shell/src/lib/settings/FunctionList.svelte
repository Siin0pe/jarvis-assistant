<script lang="ts">
  // The installed plugins (mockup `Plugins`, left column): how many are on,
  // a filter, then one row per plugin with its tools and its state.
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import { texts } from "../texts";
  import type { PluginFilter } from "../texts/plugins";
  import { stateLine } from "./functions";

  let {
    plugins,
    shown,
    filter,
    selected,
    stateOf,
    onOf,
    onfilter,
    onchoose,
  }: {
    /** Every plugin installed. */
    plugins: readonly PluginInfo[];
    /** Those the filter keeps. */
    shown: readonly PluginInfo[];
    filter: PluginFilter;
    selected: PluginId | null;
    stateOf: (info: PluginInfo) => PluginState;
    onOf: (info: PluginInfo) => boolean;
    onfilter: (filter: PluginFilter) => void;
    onchoose: (id: PluginId) => void;
  } = $props();

  const FILTERS: readonly PluginFilter[] = ["all", "on", "off"];
  const onCount = $derived(plugins.filter((info) => onOf(info)).length);
</script>

<section class="list" aria-labelledby="functions-title">
  <header>
    <h2 id="functions-title">{texts.settings.functions}</h2>
    <span class="count">{texts.functions.count(onCount, plugins.length)}</span>
  </header>
  <div class="filters" role="group" aria-label={texts.functions.filterLabel}>
    {#each FILTERS as entry (entry)}
      <button type="button" aria-pressed={filter === entry} onclick={() => onfilter(entry)}>
        {texts.functions.filters[entry]}
      </button>
    {/each}
  </div>
  {#if shown.length === 0}
    <p class="empty">{texts.functions.noneShown}</p>
  {:else}
    <ul>
      {#each shown as info (info.manifest.plugin.id)}
        {@const meta = info.manifest.plugin}
        {@const line = stateLine(stateOf(info))}
        <li>
          <button
            type="button"
            class="row"
            aria-current={meta.id === selected ? "true" : undefined}
            onclick={() => onchoose(meta.id)}
          >
            <span class="tile" aria-hidden="true">{meta.name.charAt(0)}</span>
            <span class="text">
              <span class="name">{meta.name}</span>
              <span class="detail" class:problem={line.problem}>
                {texts.functions.tools(info.manifest.engine?.tools.length ?? 0)} · {line.text}
              </span>
            </span>
            <span class="dot" class:on={onOf(info) && !line.problem} class:problem={line.problem} aria-hidden="true"></span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .list {
    background: var(--color-ground);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    overflow: hidden;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-8);
    padding: var(--space-14) var(--space-16) var(--space-10);
  }

  h2 {
    margin: 0;
    font-family: var(--font-condensed);
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
  }

  .count {
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .filters {
    display: flex;
    gap: var(--space-4);
    padding: 0 var(--space-12) var(--space-10);
  }

  .filters button {
    flex: 1;
    min-height: var(--target-compact);
    font: inherit;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
    background: transparent;
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    cursor: pointer;
  }

  .filters button[aria-pressed="true"] {
    color: var(--color-text);
    background: var(--color-surface-raised);
    border-color: var(--color-line);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .row {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    gap: var(--space-12);
    align-items: center;
    width: 100%;
    min-height: var(--target-min);
    padding: var(--space-12) var(--space-16);
    font: inherit;
    color: var(--color-text);
    text-align: left;
    background: transparent;
    border: 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    cursor: pointer;
  }

  .row:hover,
  .row[aria-current="true"] {
    background: var(--color-surface-raised);
  }

  .row[aria-current="true"] {
    box-shadow: inset 2px 0 0 var(--color-accent);
  }

  .tile {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }

  .name {
    display: block;
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }

  .detail {
    display: block;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--color-text-muted);
  }

  .dot.on {
    background: var(--color-success);
  }

  .problem {
    color: var(--color-danger);
  }

  .dot.problem {
    background: var(--color-danger);
  }

  .empty {
    margin: 0;
    padding: var(--space-16);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
