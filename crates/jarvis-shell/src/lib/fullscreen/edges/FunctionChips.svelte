<script lang="ts">
  // The full screen's chips (mockup `Main`), small buttons down its side:
  // one per plugin the core lists with a window, the one in use filled. The
  // settings and the history are two icons in the header's corner, not
  // chips. A chip opens its function's window.
  import type { PluginId } from "../../protocol/PluginId";
  import { texts } from "../../texts";
  import Chip from "../../ui/Chip.svelte";
  import type { FunctionChip } from "./functions";

  let {
    chips,
    active,
    onfunction,
  }: {
    chips: FunctionChip[];
    /** The plugin in use, filled; `null` when none is. */
    active: PluginId | null;
    onfunction: (id: PluginId) => void;
  } = $props();
</script>

{#if chips.length > 0}
  <nav class="chips" aria-label={texts.functions.label}>
    {#each chips as chip (chip.id)}
      <Chip selected={chip.id === active} onclick={() => onfunction(chip.id)}>{chip.name}</Chip>
    {/each}
  </nav>
{/if}

<style>
  .chips {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-8);
  }
</style>
