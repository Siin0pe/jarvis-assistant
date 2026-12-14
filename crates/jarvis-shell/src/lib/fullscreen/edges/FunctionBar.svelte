<script lang="ts">
  // The full screen's bar of functions: an icon for each function on, on
  // the glass of the panels between two corner brackets, down
  // the left side, across the top or down the right side as the settings
  // say. Each icon is a real button, named by its function, that opens or
  // closes its window (`aria-pressed`), or opens its page in « Fonctions »
  // when it has no window; the function in use carries the
  // still square of `StatusBadge`. The icons are `CornerActions`' buttons:
  // the accent dimmed at rest, lit on hover, focus or while open, and the
  // name in a tooltip toward the room.
  import type { FunctionBar } from "../../protocol/FunctionBar";
  import type { PluginId } from "../../protocol/PluginId";
  import { texts } from "../../texts";
  import Corners from "../../ui/Corners.svelte";
  import FunctionIcon from "../../ui/FunctionIcon.svelte";
  import type { FunctionEntry } from "./functions";

  let {
    side,
    entries,
    active,
    open,
    ontoggle,
  }: {
    side: FunctionBar;
    entries: FunctionEntry[];
    /** The function in use; `null` when none is. */
    active: PluginId | null;
    /** The functions whose window is open. */
    open: readonly PluginId[];
    /** Opens or closes a function's window, or opens its page; its button gives where it sits. */
    ontoggle: (id: PluginId, button: HTMLElement) => void;
  } = $props();
</script>

{#if entries.length > 0}
  <nav class="bar {side}" aria-label={texts.functions.label}>
    <Corners count="two" />
    {#each entries as entry (entry.id)}
      <button
        type="button"
        class="action"
        aria-label={entry.name}
        aria-pressed={entry.window ? open.includes(entry.id) : undefined}
        data-plugin={entry.id}
        onclick={(event) => ontoggle(entry.id, event.currentTarget)}
      >
        {#if entry.icon !== null}
          <span class="icon"><FunctionIcon icon={entry.icon} /></span>
        {:else}
          <span class="initial" aria-hidden="true">{entry.name.slice(0, 1)}</span>
        {/if}
        {#if entry.id === active}<span class="mark" aria-hidden="true"></span>{/if}
        <span class="tooltip" aria-hidden="true">{entry.name}</span>
      </button>
    {/each}
  </nav>
{/if}

<style>
  .bar {
    position: relative;
    display: flex;
    gap: var(--space-4);
    padding: var(--space-4);
    background: var(--color-panel-glass);
  }

  .left,
  .right {
    flex-direction: column;
  }

  .action {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--target-min);
    height: var(--target-min);
    padding: 0;
    border: 0;
    background: transparent;
    /* The accent, dimmed at rest and lit on hover, focus or while its
       window is open (ENF-07: 3:1 at rest, 4.5:1 lit; `contrast.test.mjs`
       checks both themes). */
    color: rgb(var(--color-accent-rgb) / var(--icon-rest-alpha));
    cursor: pointer;
    transition: color var(--duration-switch) var(--ease-fade);
  }

  .action:hover,
  .action:focus-visible,
  .action[aria-pressed="true"] {
    color: var(--color-accent);
  }

  .action:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset));
  }

  /* An open window: a hairline of the accent on the room's side. */
  .action[aria-pressed="true"]::after {
    content: "";
    position: absolute;
    background: var(--color-accent);
  }

  .left .action[aria-pressed="true"]::after {
    inset: var(--space-10) auto var(--space-10) calc(-1 * var(--space-4));
    width: var(--stroke-hairline);
  }

  .right .action[aria-pressed="true"]::after {
    inset: var(--space-10) calc(-1 * var(--space-4)) var(--space-10) auto;
    width: var(--stroke-hairline);
  }

  .top .action[aria-pressed="true"]::after {
    inset: auto var(--space-10) calc(-1 * var(--space-4)) var(--space-10);
    height: var(--stroke-hairline);
  }

  .icon {
    width: 20px;
    height: 20px;
  }

  .initial {
    font-family: var(--font-condensed);
    font-size: var(--text-section);
    font-weight: var(--weight-medium);
  }

  /* `StatusBadge`'s still square, by the icon's top right. */
  .mark {
    position: absolute;
    top: var(--space-10);
    right: var(--space-10);
    width: var(--space-6);
    height: var(--space-6);
    background: var(--color-accent);
  }

  .tooltip {
    position: absolute;
    z-index: 1;
    padding: var(--space-2) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-caption);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--duration-switch) var(--ease-fade),
      visibility var(--duration-switch);
  }

  /* Against the button, toward the room: the pointer can move onto it
     (WCAG 1.4.13). */
  .left .tooltip {
    left: 100%;
    top: 50%;
    transform: translateY(-50%);
  }

  .right .tooltip {
    right: 100%;
    top: 50%;
    transform: translateY(-50%);
  }

  .top .tooltip {
    top: 100%;
    left: 50%;
    transform: translateX(-50%);
  }

  .action:hover .tooltip,
  .action:focus-visible .tooltip {
    opacity: 1;
    visibility: visible;
  }

  @media (prefers-reduced-motion: reduce) {
    .action,
    .tooltip {
      transition: none;
    }
  }
</style>
