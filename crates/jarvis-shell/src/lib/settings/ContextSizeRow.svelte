<script lang="ts">
  // « Contexte » (`CoreSettings::contextSize`): Automatic, 32k, 128k or
  // 256k, what the context holds, the size the running model was launched
  // with (`used`, from the telemetry) and, for a model the user brought, that
  // it keeps 32k.
  import type { Send } from "../bridge/send";
  import type { ContextSize } from "../protocol/ContextSize";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import { texts } from "../texts";
  import ChoiceRow from "./ChoiceRow.svelte";

  let {
    settings,
    send,
    used,
    brought,
  }: { settings: CoreSettings | null; send: Send; used: number | null; brought: boolean } = $props();

  /** What the choice does, the size in use and the limit of a brought model. */
  function lines(current: ContextSize): string[] {
    const said: string[] = [];
    // « Automatique » says what it may take only until the size it took is known.
    if (current !== "automatic" || used === null) said.push(texts.contextSize.choices[current].help);
    if (used !== null) said.push(texts.contextSize.used(used));
    if (brought) said.push(texts.contextSize.brought);
    return said;
  }
</script>

<ChoiceRow
  class="context-size"
  field="contextSize"
  values={["automatic", "32k", "128k", "256k"]}
  words={texts.contextSize}
  help={texts.contextSize.intro}
  {lines}
  {settings}
  {send}
/>
