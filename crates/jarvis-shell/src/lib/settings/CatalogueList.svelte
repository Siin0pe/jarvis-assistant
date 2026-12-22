<script lang="ts">
  // The servers of the catalogue (ADR-0104, ADR-0121), each with what it
  // reads and changes, and the button that links the user's account.
  import type { CatalogueEntry } from "../protocol/CatalogueEntry";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";

  let {
    entries,
    working,
    onlink,
  }: {
    entries: readonly CatalogueEntry[];
    /** A command is under way: the buttons wait. */
    working: boolean;
    onlink: (entry: CatalogueEntry) => void;
  } = $props();

  const id = $props.id();
</script>

<h3 id="{id}-title" class="text-label">{texts.connections.dialog.known}</h3>
<ul aria-labelledby="{id}-title">
  {#each entries as entry (entry.id)}
    <li>
      <div class="about">
        <p class="name">{entry.name}</p>
        <p class="what">
          {texts.connections.dialog.reads(entry.reads.map((one) => texts.connections.reading[one]).join(", "))}
        </p>
        <p class="what">
          {texts.connections.dialog.changes(entry.changes.map((one) => texts.connections.changing[one]).join(", "))}
        </p>
      </div>
      <Button
        variant="primary"
        aria-label={texts.connections.dialog.linkNamed(entry.name)}
        aria-disabled={working}
        onclick={() => onlink(entry)}
      >
        {texts.connections.dialog.link}
      </Button>
    </li>
  {/each}
</ul>

<style>
  h3,
  p,
  ul {
    margin: 0;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-16);
  }

  .about {
    min-width: 0;
  }

  .name {
    font-weight: var(--weight-semibold);
  }

  .what {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }
</style>
