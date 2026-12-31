<script lang="ts">
  // One line of the list in « Fonctions », shaped as a `SwitchRow`: the
  // name and « N outils · activée » open the function's page, and its
  // switch sits on the right. A connection's line has no switch: it is
  // connected from its page. The chosen line is filled.
  import ListItem from "../ui/ListItem.svelte";
  import Switch from "../ui/Switch.svelte";

  let {
    name,
    line,
    problem = false,
    on = null,
    chosen,
    switching = false,
    onchoose,
    onswitch,
  }: {
    name: string;
    /** Under the name: its tools and its state. */
    line: string;
    /** The state is a problem. */
    problem?: boolean;
    /** The switch's position, as the core says it; `null` draws no switch. */
    on?: boolean | null;
    /** Its page is the one shown. */
    chosen: boolean;
    /** A move is on its way to the core. */
    switching?: boolean;
    onchoose: () => void;
    /** The user moved the switch to `on`. */
    onswitch?: (on: boolean) => void;
  } = $props();

  /**
   * The drawn position: the core's. A move is put back at once and only
   * asked for; the switch moves when `on` does.
   */
  let shown = $derived(on ?? false);
</script>

<li class="item" class:chosen class:off={on === false}>
  <ListItem stack bare class="row" aria-current={chosen ? "true" : undefined} onclick={onchoose}>
    <span class="name">{name}</span>
    <span class="detail" class:problem>{line}</span>
  </ListItem>
  {#if on !== null}
    <Switch
      bind:checked={shown}
      label={name}
      pending={switching}
      onchange={() => {
        const wanted = shown;
        shown = on ?? false;
        onswitch?.(wanted);
      }}
    />
  {/if}
</li>

<style>
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding-right: var(--space-12);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
  }

  .item:hover {
    background: var(--color-accent-fill);
  }

  .item.chosen {
    background: var(--color-surface-raised);
  }

  .item :global(.row) {
    gap: 0;
    min-height: var(--target-min);
    padding: var(--space-12);
  }

  .item :global(.row:focus-visible) {
    outline-offset: calc(-1 * var(--focus-offset));
  }

  .name {
    display: block;
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }

  .detail {
    display: block;
    font-size: var(--text-small);
    font-weight: var(--weight-regular);
    color: var(--color-text-soft);
  }

  .off .detail {
    color: var(--color-text-muted);
  }

  .detail.problem {
    color: var(--color-danger);
  }
</style>
