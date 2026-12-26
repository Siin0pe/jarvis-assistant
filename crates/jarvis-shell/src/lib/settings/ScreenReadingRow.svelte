<script lang="ts">
  // « Lecture de l'écran » (`CoreSettings::screenReading`, ADR-0088): fast
  // or precise, each with its measured time.
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import { texts } from "../texts";
  import ChoiceRow from "./ChoiceRow.svelte";

  let { settings, send }: { settings: CoreSettings | null; send: Send } = $props();
</script>

<ChoiceRow
  field="screenReading"
  name="screen-reading"
  values={["fast", "precise"]}
  words={texts.screenReading}
  {settings}
  {send}
/>
