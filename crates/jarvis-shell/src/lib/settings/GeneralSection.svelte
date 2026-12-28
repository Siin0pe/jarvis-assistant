<script lang="ts">
  // « Général »: the language of the HUD and of the answers, the light
  // theme's switch (`theme.select`), the models folder line
  // (`modelsFolder.*`), the place of the full screen's bar of functions, the
  // start with the computer and « Relancer l'accueil ». No other section is
  // about how Jarvis looks or starts.
  import type { Send } from "../bridge/send";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import AutostartRow from "./AutostartRow.svelte";
  import FunctionBarRow from "./FunctionBarRow.svelte";
  import LanguageRow from "./LanguageRow.svelte";
  import ModelsFolderRow from "./ModelsFolderRow.svelte";
  import RestartJourneyRow from "./RestartJourneyRow.svelte";
  import SwitchRow from "./SwitchRow.svelte";
  import type { ThemeChoice } from "./theme.svelte";

  let { hud, send, theme }: { hud: HudState; send: Send; theme: ThemeChoice } = $props();
</script>

<div class="rows">
  <LanguageRow {hud} {send} />
  <SwitchRow
    title={texts.theme.title}
    status={theme.problem}
    problem={theme.problem !== null}
    checked={theme.appearance === "light"}
    disabled={theme.current === null}
    pending={theme.busy}
    onchange={(on) => void theme.select(on ? "light" : "dark")}
  />
  <ModelsFolderRow {hud} {send} />
  <FunctionBarRow {hud} {send} />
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
