<script lang="ts">
  // The servers of the catalogue (ADR-0104) as the choices of the window's
  // field: the field keeps the focus and names the selected one.
  import type { CatalogueEntry } from "../protocol/CatalogueEntry";
  import type { CatalogueId } from "../protocol/CatalogueId";
  import { texts } from "../texts";
  import ServiceIcon from "./connect/ServiceIcon.svelte";

  let {
    id,
    entries,
    filtered,
    selected,
    added,
    onpick,
  }: {
    /** The list's id; each choice's is `{id}-{entry.id}`. */
    id: string;
    entries: readonly CatalogueEntry[];
    /** The field narrows the list. */
    filtered: boolean;
    selected: number;
    /** The servers already among the connections. */
    added: ReadonlySet<CatalogueId>;
    onpick: (entry: CatalogueEntry) => void;
  } = $props();

  function onkeydown(event: KeyboardEvent, entry: CatalogueEntry): void {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    onpick(entry);
  }
</script>

<p id="{id}-title" class="title">
  {filtered ? texts.connections.dialog.knownOne : texts.connections.dialog.knownMany}
</p>
<ul {id} role="listbox" aria-labelledby="{id}-title">
  {#each entries as entry, index (entry.id)}
    <li
      id="{id}-{entry.id}"
      role="option"
      tabindex="-1"
      aria-selected={index === selected}
      onclick={() => onpick(entry)}
      onkeydown={(event) => onkeydown(event, entry)}
    >
      <ServiceIcon service={entry.id} />
      <div class="about">
        <p class="name">{entry.name}</p>
        <p class="what">{texts.connections.dialog.summary[entry.id]}</p>
      </div>
      <span class:done={added.has(entry.id)} class="go">
        {added.has(entry.id) ? texts.connections.dialog.added : texts.connections.dialog.choose}
      </span>
    </li>
  {/each}
</ul>

<style>
  p,
  ul {
    margin: 0;
  }

  .title {
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    padding: var(--space-10);
    border: var(--stroke-hairline) solid transparent;
    cursor: pointer;
  }

  li:hover {
    background: var(--color-accent-fill);
  }

  li[aria-selected="true"] {
    border-color: var(--color-line);
    background: var(--color-accent-fill);
  }

  .about {
    flex: 1;
    min-width: 0;
  }

  .name {
    font-weight: var(--weight-semibold);
  }

  .what {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .go {
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .done {
    color: var(--color-success);
  }
</style>
