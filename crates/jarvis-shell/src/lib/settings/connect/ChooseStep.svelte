<script lang="ts">
  // The first step: one field for a service's name or a server's address,
  // over the services Jarvis knows or what came of what was typed. Arrows
  // move the choice in the list, Enter applies it.
  import type { Snippet } from "svelte";
  import type { CatalogueEntry } from "../../protocol/CatalogueEntry";
  import type { ConnectionInfo } from "../../protocol/ConnectionInfo";
  import { texts } from "../../texts";
  import TextField from "../../ui/TextField.svelte";
  import CatalogueList from "../CatalogueList.svelte";
  import { addedAt, looksLikeAddress, matching } from "../connections";

  let {
    value = $bindable(""),
    entries,
    connections,
    invalid = false,
    onedit,
    onpick,
    onenter,
    children,
  }: {
    value?: string;
    entries: readonly CatalogueEntry[];
    connections: readonly ConnectionInfo[];
    invalid?: boolean;
    /** The field changed: what came of the last text goes. */
    onedit: () => void;
    onpick: (entry: CatalogueEntry) => void;
    /** Enter with no service of the list to choose. */
    onenter: (typed: string) => void;
    /** What came of what was typed, in place of the list. */
    children?: Snippet;
  } = $props();

  const id = $props.id();
  let selected = $state(0);
  const shown = $derived(matching(entries, value));
  const listed = $derived(children === undefined && shown.length > 0);
  const choice = $derived(Math.min(selected, shown.length - 1));
  const added = $derived(new Set(shown.filter((entry) => addedAt(connections, entry.url)).map((entry) => entry.id)));

  function oninput(): void {
    selected = 0;
    onedit();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && listed) {
      event.preventDefault();
      selected = (choice + (event.key === "ArrowDown" ? 1 : shown.length - 1)) % shown.length;
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (listed) onpick(shown[choice]);
      else if (children !== undefined || value.trim() !== "") onenter(value.trim());
    }
  }
</script>

<TextField
  label={texts.connections.dialog.field}
  showLabel
  {invalid}
  placeholder={texts.connections.dialog.placeholder}
  role="combobox"
  aria-expanded={listed}
  aria-controls="{id}-list"
  aria-activedescendant={listed ? `${id}-list-${shown[choice].id}` : undefined}
  autocomplete="off"
  spellcheck={false}
  bind:value
  {oninput}
  {onkeydown}
/>
{#if children !== undefined}
  {@render children()}
{:else}
  {#if listed}
    <CatalogueList id="{id}-list" entries={shown} filtered={value.trim() !== ""} selected={choice} {added} {onpick} />
    <p class="hint">{texts.connections.dialog.keys}</p>
  {:else if value.trim() !== ""}
    <p class="hint">
      {looksLikeAddress(value) ? texts.connections.dialog.enterAddress : texts.connections.dialog.enterName}
    </p>
  {/if}
{/if}

<style>
  .hint {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
