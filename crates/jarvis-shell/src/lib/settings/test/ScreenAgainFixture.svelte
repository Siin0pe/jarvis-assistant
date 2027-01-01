<script lang="ts">
  // « Fonctions » under a screen the navigator asks for again: a new object
  // that names the same function, here none.
  import type { Send } from "../../bridge/send";
  import type { PluginId } from "../../protocol/PluginId";
  import type { HudState } from "../../stores/hud";
  import Button from "../../ui/Button.svelte";
  import FunctionsSection from "../FunctionsSection.svelte";

  let { hud, send }: { hud: HudState; send: Send } = $props();
  let screen = $state.raw<{ plugin?: PluginId }>({});
</script>

<Button class="again" onclick={() => (screen = { ...screen })}>again</Button>
<FunctionsSection {hud} {send} nav={{ open: () => {} }} opened={screen.plugin} />
