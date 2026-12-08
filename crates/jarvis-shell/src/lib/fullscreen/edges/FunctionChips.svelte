<script lang="ts">
  // The full screen's chips (JAR-145, mockup `Main`): one per plugin the core
  // lists with something to show, the one in use filled. The settings and the
  // history are two icons in the header's corner, not chips (JAR-194). A
  // plugin's own popup comes with its ticket (JAR-160 to JAR-163): until then
  // its chip opens its page of the settings.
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
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-12);
  }
</style>
