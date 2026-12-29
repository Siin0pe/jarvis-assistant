<script lang="ts">
  // « Carte graphique » (`CoreSettings::graphics`, ADR-0125): what the
  // language model runs on. A choice the machine has no card for is served
  // as « Automatique » is, which each text says.
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import { texts } from "../texts";
  import ChoiceRow from "./ChoiceRow.svelte";

  let { settings, send }: { settings: CoreSettings | null; send: Send } = $props();
</script>

<ChoiceRow
  field="graphics"
  name="graphics"
  values={["automatic", "cuda", "vulkan", "processor"]}
  words={texts.graphics}
  {settings}
  {send}
/>
