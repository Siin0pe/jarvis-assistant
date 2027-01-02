<script lang="ts">
  // « Recherche des outils » (`CoreSettings::toolSearch`, ADR-0236): one
  // switch, applied at once without starting the language model again.
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import { texts } from "../texts";
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import Row from "../ui/Row.svelte";
  import { SettingChoice } from "./choice.svelte";

  let { settings, send }: { settings: CoreSettings | null; send: Send } = $props();

  const words = texts.toolSearch;

  // The row stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new SettingChoice<"toolSearch", boolean>(
    send,
    () => settings,
    (shown, toolSearch) => ({ ...shown, toolSearch }),
    words,
  );

  void choice.load();
</script>

{#if choice.shown !== null}
  <Row title={words.title} help={words.help} status={choice.problem?.text ?? null} problem>
    {#snippet control(id, helpId)}
      <CoreSwitch
        {id}
        aria-describedby={helpId}
        checked={choice.shown?.toolSearch === true}
        onchange={(on) => void choice.choose("toolSearch", on)}
      />
    {/snippet}
  </Row>
{/if}
