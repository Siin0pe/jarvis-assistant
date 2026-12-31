<script lang="ts">
  // A function's icon, chosen by name in its manifest (`[plugin] icon`), from
  // the HUD's set, the size of its box.
  import type { PluginIcon } from "../protocol/PluginIcon";
  import Icon from "./Icon.svelte";

  let { icon }: { icon: PluginIcon } = $props();
</script>

<Icon name={icon} />
