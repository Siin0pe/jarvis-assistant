<script lang="ts" module>
  import type { CatalogueId } from "../protocol/CatalogueId";

  /** One choice of the list. */
  export interface Choice {
    /** Names the choice's id, `{list id}-{key}`. */
    key: string;
    service: CatalogueId | null;
    /** The letter drawn for a service with no icon. */
    letter?: string;
    name: string;
    what: string;
    go: string;
    /** The choice is done already. */
    done?: boolean;
    /** The choice is one to be wary of. */
    warned?: boolean;
  }
</script>

<script lang="ts">
  // The choices of the window's field: the known services (ADR-0104) or the
  // servers a search found (ADR-0140). The field keeps the focus and names
  // the selected one.
  import ServiceIcon from "./connect/ServiceIcon.svelte";

  let {
    id,
    title,
    choices,
    selected,
    onpick,
  }: {
    id: string;
    title: string;
    choices: readonly Choice[];
    selected: number;
    onpick: (index: number) => void;
  } = $props();

  // The field keeps the focus: the list brings its selected choice into view.
  let list: HTMLUListElement | undefined = $state();
  $effect(() => {
    list?.children[selected]?.scrollIntoView({ block: "nearest" });
  });

  function onkeydown(event: KeyboardEvent, index: number): void {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    onpick(index);
  }
</script>

<p id="{id}-title" class="title">{title}</p>
<ul bind:this={list} {id} role="listbox" aria-labelledby="{id}-title">
  {#each choices as choice, index (choice.key)}
    <li
      id="{id}-{choice.key}"
      role="option"
      tabindex="-1"
      aria-selected={index === selected}
      onclick={() => onpick(index)}
      onkeydown={(event) => onkeydown(event, index)}
    >
      <ServiceIcon service={choice.service} letter={choice.letter} />
      <div class="about">
        <p class="name">{choice.name}</p>
        <p class="what" class:warned={choice.warned}>{choice.what}</p>
      </div>
      <span class:done={choice.done} class="go">{choice.go}</span>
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
    padding: var(--space-8);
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
    overflow-wrap: anywhere;
  }

  .warned {
    color: var(--color-warning);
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
