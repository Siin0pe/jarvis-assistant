<script lang="ts">
  // The installed plugins (mockup `Plugins`, left column), in a panel of the
  // HUD: how many are on, a filter, then one row per plugin with its mark,
  // its tools and its state. A function that is on is lit, one that is off
  // is muted, so the list reads at a glance. The connections to services
  // online follow, tagged « Connexion », and the button that adds one.
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { PluginState } from "../protocol/PluginState";
  import { texts } from "../texts";
  import type { PluginFilter } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import Corners from "../ui/Corners.svelte";
  import { connectionLine, connectionTools, isConnected } from "./connections";
  import FunctionTile from "./FunctionTile.svelte";
  import { stateLine } from "./functions";

  let {
    plugins,
    shown,
    filter,
    selected,
    connections,
    shownConnections,
    stateOf,
    onOf,
    onfilter,
    onchoose,
    onchooseconnection,
    onadd,
  }: {
    /** Every plugin installed. */
    plugins: readonly PluginInfo[];
    /** Those the filter keeps. */
    shown: readonly PluginInfo[];
    filter: PluginFilter;
    /** The plugin or connection whose page is shown. */
    selected: PluginId | ConnectionId | null;
    /** Every connection recorded, with its last state. */
    connections: readonly ConnectionInfo[];
    /** Those the filter keeps. */
    shownConnections: readonly ConnectionInfo[];
    stateOf: (info: PluginInfo) => PluginState;
    onOf: (info: PluginInfo) => boolean;
    onfilter: (filter: PluginFilter) => void;
    onchoose: (id: PluginId) => void;
    onchooseconnection: (id: ConnectionId) => void;
    onadd: () => void;
  } = $props();

  const FILTERS: readonly PluginFilter[] = ["all", "on", "off"];
  const onCount = $derived(
    plugins.filter((info) => onOf(info)).length + connections.filter((info) => isConnected(info.state)).length,
  );
</script>

<section class="list" aria-labelledby="functions-title">
  <Corners count="two" />
  <header>
    <h2 id="functions-title" class="text-section">{texts.settings.functions}</h2>
    <span class="count">{texts.functions.count(onCount, plugins.length + connections.length)}</span>
  </header>
  <div class="filters" role="group" aria-label={texts.functions.filterLabel}>
    {#each FILTERS as entry (entry)}
      <button type="button" aria-pressed={filter === entry} onclick={() => onfilter(entry)}>
        {texts.functions.filters[entry]}
      </button>
    {/each}
  </div>
  {#if shown.length === 0 && shownConnections.length === 0}
    <p class="empty">{texts.functions.noneShown}</p>
  {:else}
    <ul>
      {#each shown as info (info.manifest.plugin.id)}
        {@const meta = info.manifest.plugin}
        {@const line = stateLine(stateOf(info))}
        {@const lit = onOf(info) && !line.problem}
        <li>
          <button
            type="button"
            class="row"
            class:off={!lit && !line.problem}
            aria-current={meta.id === selected ? "true" : undefined}
            onclick={() => onchoose(meta.id)}
          >
            <FunctionTile name={meta.name} on={lit} problem={line.problem} />
            <span class="text">
              <span class="name">{meta.name}</span>
              <span class="detail" class:problem={line.problem}>
                {texts.functions.tools(info.manifest.engine?.tools.length ?? 0)} · {line.text}
              </span>
            </span>
            <span class="dot" class:on={lit} class:problem={line.problem} aria-hidden="true"></span>
          </button>
        </li>
      {/each}
      {#each shownConnections as info (info.connection.id)}
        {@const line = connectionLine(info.state)}
        {@const lit = isConnected(info.state)}
        <li>
          <button
            type="button"
            class="row"
            class:off={!lit && !line.problem}
            aria-current={info.connection.id === selected ? "true" : undefined}
            onclick={() => onchooseconnection(info.connection.id)}
          >
            <FunctionTile name={info.connection.name} on={lit} problem={line.problem} />
            <span class="text">
              <span class="name">{info.connection.name} <span class="tag">{texts.connections.tag}</span></span>
              <span class="detail" class:problem={line.problem}>
                {lit ? `${texts.functions.tools(connectionTools(info.state).length)} · ${line.text}` : line.text}
              </span>
            </span>
            <span class="dot" class:on={lit} class:problem={line.problem} aria-hidden="true"></span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="add">
    <Button size="compact" onclick={onadd}>{texts.connections.add}</Button>
  </div>
</section>

<style>
  .list {
    position: relative;
    padding-bottom: var(--space-8);
    background: var(--color-panel-glass);
    border: var(--stroke-hairline) solid var(--color-line-faint);
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-8);
    padding: var(--space-18) var(--space-18) var(--space-12);
  }

  h2 {
    margin: 0;
    line-height: var(--leading-title);
  }

  .count {
    font-family: var(--font-condensed);
    font-size: var(--text-caption);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-text-muted);
  }

  /* A segmented control, as a tool's permission levels: the held filter
     filled and chamfered on `::before`, so the focus outline stays whole. */
  .filters {
    display: flex;
    gap: var(--space-2);
    margin: 0 var(--space-18) var(--space-14);
    padding: var(--space-2);
    border: var(--stroke-hairline) solid var(--color-line);
  }

  .filters button {
    position: relative;
    isolation: isolate;
    flex: 1;
    min-height: var(--target-compact);
    padding: 0 var(--space-6);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-text-soft);
    background: transparent;
    border: 0;
    cursor: pointer;
  }

  .filters button::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    clip-path: var(--clip-chamfer-sm);
  }

  .filters button:hover::before {
    background: var(--color-accent-fill);
  }

  .filters button:focus-visible {
    outline-offset: var(--focus-offset-chamfer);
  }

  .filters button[aria-pressed="true"] {
    color: var(--color-on-accent);
    font-weight: var(--weight-semibold);
  }

  .filters button[aria-pressed="true"]::before {
    background: var(--color-accent);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    list-style: none;
    margin: 0;
    padding: 0 var(--space-8);
  }

  .row {
    position: relative;
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    gap: var(--space-12);
    align-items: center;
    width: 100%;
    min-height: var(--target-min);
    padding: var(--space-10) var(--space-10);
    font: inherit;
    color: var(--color-text);
    text-align: left;
    background: transparent;
    border: 0;
    cursor: pointer;
  }

  .row:hover {
    background: var(--color-accent-fill);
  }

  .row[aria-current="true"] {
    background: var(--color-accent-fill);
    box-shadow: inset 2px 0 0 var(--color-accent);
  }

  .row:focus-visible {
    outline: var(--focus-ring);
    outline-offset: calc(-1 * var(--focus-offset));
  }

  .name {
    display: block;
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }

  .off .name {
    color: var(--color-text-soft);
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
    width: 7px;
    height: 7px;
    border-radius: 50%;
    border: var(--stroke-hairline) solid var(--color-text-muted);
  }

  .dot.on {
    border-color: var(--color-accent);
    background: var(--color-accent);
    box-shadow: 0 0 8px var(--color-accent);
  }

  .problem {
    color: var(--color-danger);
  }

  .dot.problem {
    border-color: var(--color-danger);
    background: var(--color-danger);
  }

  .tag {
    margin-left: var(--space-4);
    padding: 0 var(--space-4);
    border: var(--stroke-hairline) solid var(--color-line);
    font-family: var(--font-condensed);
    font-size: var(--text-micro);
    font-weight: var(--weight-regular);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-accent);
    vertical-align: middle;
  }

  .add {
    display: flex;
    padding: var(--space-12) var(--space-18) var(--space-6);
  }

  .empty {
    margin: 0;
    padding: var(--space-8) var(--space-18) var(--space-12);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
