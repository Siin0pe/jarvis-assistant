<script lang="ts" module>
  /** One choice of the list. */
  export interface Choice {
    /** Names the choice's id, `{list id}-{key}`. */
    key: string;
    /** The icon's SVG path, `null` for a letter or the globe. */
    icon: string | null;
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
  // The choices of the window's field: the known services (ADR-0238) or the
  // servers a search found (ADR-0238). The field keeps the focus and names
  // the selected one.
  import Row from "../ui/Row.svelte";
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

<p id="{id}-title" class="title text-caption">{title}</p>
<ul bind:this={list} {id} role="listbox" aria-labelledby="{id}-title">
  {#each choices as choice, index (choice.key)}
    {#snippet drawn()}
      <ServiceIcon icon={choice.icon} letter={choice.letter} />
    {/snippet}
    {#snippet state()}
      <span class:done={choice.done} class="go text-caption">{choice.go}</span>
    {/snippet}
    <Row
      as="li"
      id="{id}-{choice.key}"
      role="option"
      tabindex={-1}
      aria-selected={index === selected}
      onclick={() => onpick(index)}
      onkeydown={(event) => onkeydown(event, index)}
      lead={drawn}
      title={choice.name}
      help={choice.what}
      tone={choice.warned ? "warning" : null}
      actions={state}
    />
  {/each}
</ul>

<style>
  p,
  ul {
    margin: 0;
  }

  .title {
    color: var(--color-text-muted);
  }

  ul {
    padding: 0;
    list-style: none;
  }

  /* The HUD's lines, lit as a list's entries are. */
  ul > :global(.row) {
    gap: var(--space-12);
    padding: var(--space-8) var(--space-12);
    cursor: pointer;
  }

  ul > :global(.row:hover) {
    background: var(--color-accent-fill);
  }

  ul > :global(.row[aria-selected="true"]) {
    background: var(--color-surface-raised);
    box-shadow: inset var(--stroke-mark) 0 0 var(--color-accent);
  }

  .go {
    color: var(--color-accent);
  }

  .done {
    color: var(--color-success);
  }
</style>
