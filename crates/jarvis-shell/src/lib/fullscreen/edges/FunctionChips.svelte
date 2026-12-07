<script lang="ts">
  // The full screen's chips (JAR-145, mockup `Main`): one per plugin the core
  // lists with something to show, the one in use filled, then « Réglages »
  // and « Historique ». A plugin's own popup comes with its ticket
  // (JAR-160 to JAR-163): until then its chip opens its page of the settings.
  import type { PluginId } from "../../protocol/PluginId";
  import { texts } from "../../texts";
  import Chip from "../../ui/Chip.svelte";
  import type { FunctionChip } from "./functions";

  let {
    chips,
    active,
    onfunction,
    onsettings,
    onhistory,
  }: {
    chips: FunctionChip[];
    /** The plugin in use, filled; `null` when none is. */
    active: PluginId | null;
    onfunction: (id: PluginId) => void;
    onsettings: () => void;
    onhistory: () => void;
  } = $props();
</script>

<nav class="chips" aria-label={texts.functions.label}>
  {#each chips as chip (chip.id)}
    <Chip selected={chip.id === active} onclick={() => onfunction(chip.id)}>{chip.name}</Chip>
  {/each}
  <Chip onclick={onsettings}>{texts.nav.settings}</Chip>
  <Chip onclick={onhistory}>{texts.nav.history}</Chip>
</nav>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-12);
  }
</style>
