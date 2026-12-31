<script lang="ts" generics="Value extends string">
  // A tab list: Tab reaches the shown tab, and the arrows show another. The
  // caller draws the panel, with the id `panel`, and names it by the shown
  // tab, `{id}-tab-{value}`.
  import { rovingTarget } from "./roving";

  let {
    tabs,
    selected,
    onselect,
    label,
    id,
    panel,
  }: {
    tabs: readonly { value: Value; label: string }[];
    selected: Value;
    onselect: (value: Value) => void;
    /** The list's accessible name. */
    label: string;
    /** The prefix of each tab's id. */
    id: string;
    /** The panel the tabs control. */
    panel: string;
  } = $props();

  function onkeydown(event: KeyboardEvent, index: number): void {
    const target = rovingTarget(event.key, index, tabs.length);
    if (target === null) return;
    event.preventDefault();
    const { value } = tabs[target];
    onselect(value);
    document.getElementById(`${id}-tab-${value}`)?.focus();
  }
</script>

<div class="tabs" role="tablist" aria-label={label}>
  {#each tabs as tab, index (tab.value)}
    <button
      type="button"
      role="tab"
      id="{id}-tab-{tab.value}"
      aria-selected={tab.value === selected}
      aria-controls={panel}
      tabindex={tab.value === selected ? 0 : -1}
      onclick={() => onselect(tab.value)}
      onkeydown={(event) => onkeydown(event, index)}
    >
      {tab.label}
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    gap: var(--space-4);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  button {
    min-height: var(--target-min);
    padding: var(--space-8) var(--space-12);
    font: inherit;
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    color: var(--color-text-muted);
    background: transparent;
    border: 0;
    border-bottom: var(--stroke-mark) solid transparent;
    cursor: pointer;
  }

  button:hover {
    color: var(--color-text);
  }

  button[aria-selected="true"] {
    color: var(--color-text);
    border-bottom-color: var(--color-accent);
  }
</style>
