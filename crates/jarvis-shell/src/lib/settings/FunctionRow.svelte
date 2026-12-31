<script lang="ts">
  // One line of the list in « Fonctions »: the
  // name and « N outils · activée » open the function's page, and its
  // switch sits on the right. A connection's line has no switch: it is
  // connected from its page. The chosen line is filled.
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import Row from "../ui/Row.svelte";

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
</script>

{#snippet toggle()}
  <CoreSwitch checked={on ?? false} label={name} pending={switching} onchange={(wanted) => onswitch?.(wanted)} />
{/snippet}

<Row
  as="li"
  class={["function-row", "item", { chosen, off: on === false }]}
  title={name}
  help={line}
  tone={problem ? "problem" : null}
  current={chosen}
  {onchoose}
  control={on === null ? undefined : toggle}
/>

<style>
  /* Over the row's own padding and ground: the chosen line is filled, and
     its button reaches the line's edges. */
  :global(li.row.function-row) {
    padding: 0 var(--space-12) 0 0;
  }

  :global(li.row.function-row .choose) {
    min-height: var(--target-min);
    padding: var(--space-12);
  }

  :global(li.row.function-row .choose:focus-visible) {
    outline-offset: calc(-1 * var(--focus-offset));
  }

  :global(li.row.function-row .help:not([data-tone="error"])) {
    color: var(--color-text-soft);
  }

  /* A function switched off reads quieter than one that is on. */
  :global(li.row.function-row.off .help:not([data-tone="error"])) {
    color: var(--color-text-muted);
  }

  :global(li.row.function-row:hover) {
    background: var(--color-accent-fill);
  }

  :global(li.row.function-row.chosen) {
    background: var(--color-surface-raised);
  }
</style>
