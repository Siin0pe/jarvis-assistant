<script lang="ts">
  // The full screen's bar of functions: an icon for each function on that
  // has a window, in a glass frame with two brackets, down
  // the left side, across the top or down the right side as the settings
  // say. Each icon is a real button, named by its function, that opens or
  // closes its window (`aria-pressed`); the function in use carries the
  // still square of `StatusBadge`. Each is an `IconButton`, its name in a
  // tooltip toward the room.
  import type { FunctionBar } from "../../protocol/FunctionBar";
  import type { PluginId } from "../../protocol/PluginId";
  import { texts } from "../../texts";
  import FunctionIcon from "../../ui/FunctionIcon.svelte";
  import IconButton from "../../ui/IconButton.svelte";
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
    /** Opens or closes a function's window; its button gives where it sits. */
    ontoggle: (id: PluginId, button: HTMLElement) => void;
  } = $props();

  /** The side a tooltip opens on, away from the bar's edge of the screen. */
  const TOWARD_ROOM = { left: "right", right: "left", top: "below" } as const;
</script>

{#if entries.length > 0}
  <nav class="bar frame-glass bracketed two-corners {side}" aria-label={texts.functions.label}>
    {#each entries as entry (entry.id)}
      <IconButton
        label={entry.name}
        tip={TOWARD_ROOM[side]}
        pressed={open.includes(entry.id)}
        mark={entry.id === active}
        data-plugin={entry.id}
        onclick={(event) => ontoggle(entry.id, event.currentTarget)}
      >
        {#if entry.icon !== null}
          <FunctionIcon icon={entry.icon} />
        {:else}
          <span class="initial" aria-hidden="true">{entry.name.slice(0, 1)}</span>
        {/if}
      </IconButton>
    {/each}
  </nav>
{/if}

<style>
  .bar {
    position: relative;
    display: flex;
    gap: var(--space-4);
    /* A layer of its own: its tooltips stay over the panels. */
    z-index: var(--layer-raised);
    padding: var(--space-4);
  }

  .left,
  .right {
    flex-direction: column;
  }

  /* An open window: a hairline of the accent on the room's side. */
  .bar :global(.action[aria-pressed="true"]::after) {
    content: "";
    position: absolute;
    background: var(--color-accent);
  }

  .left :global(.action[aria-pressed="true"]::after) {
    inset: var(--space-8) auto var(--space-8) calc(-1 * var(--space-4));
    width: var(--stroke-hairline);
  }

  .right :global(.action[aria-pressed="true"]::after) {
    inset: var(--space-8) calc(-1 * var(--space-4)) var(--space-8) auto;
    width: var(--stroke-hairline);
  }

  .top :global(.action[aria-pressed="true"]::after) {
    inset: auto var(--space-8) calc(-1 * var(--space-4)) var(--space-8);
    height: var(--stroke-hairline);
  }

  .initial {
    font-family: var(--font-condensed);
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }
</style>
