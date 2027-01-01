<script lang="ts">
  // « Général »: the language of the HUD and of the answers, the theme, dark
  // or light (`theme.select`), the models folder line (`modelsFolder.*`), the
  // start with the computer and « Relancer l'accueil ».
  import type { Send } from "../bridge/send";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Row from "../ui/Row.svelte";
  import Segmented from "../ui/Segmented.svelte";
  import AutostartRow from "./AutostartRow.svelte";
  import LanguageRow from "./LanguageRow.svelte";
  import ModelsFolderRow from "./ModelsFolderRow.svelte";
  import RestartJourneyRow from "./RestartJourneyRow.svelte";
  import type { ThemeChoice } from "./theme.svelte";

  let { hud, send, theme }: { hud: HudState; send: Send; theme: ThemeChoice } = $props();

  const appearances = $derived([
    { value: "dark" as const, label: texts.theme.dark },
    { value: "light" as const, label: texts.theme.light },
  ]);
</script>

<div class="rows">
  <LanguageRow {hud} {send} />
  <Row title={texts.theme.title} status={theme.problem} problem={theme.problem !== null}>
    {#snippet actions(titleId)}
      <Segmented
        labelledby={titleId}
        options={appearances}
        value={theme.current === null ? null : theme.appearance}
        disabled={theme.current === null || theme.busy}
        onchoose={(appearance) => void theme.select(appearance)}
      />
    {/snippet}
  </Row>
  <ModelsFolderRow {hud} {send} />
  <AutostartRow {send} />
  <RestartJourneyRow {send} />
</div>

<style>
  .rows {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-16);
  }
</style>
