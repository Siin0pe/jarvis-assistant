<script lang="ts">
  // The settings: one entry per section, as
  // the mockup orders them. « Fonctions » holds the plugins, their tools'
  // permissions and rules, « Général » the light theme, the start with the
  // computer and the welcome, « Affichage » the mode, the screen and the
  // resolution of the main window, « Modèle et voix » the model choice and the
  // voice, « Écoute et mémoire » the listening commands and the memory,
  // « Confidentialité » the erasing, Jarvis's folders and the forbidden and
  // protected ones, and « Mises à jour » the updates.
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import type { Navigator } from "../nav/navigator.svelte";
  import { SETTINGS_SECTIONS, type SettingsSection } from "../nav/screen";
  import type { PluginId } from "../protocol/PluginId";
  import DisplaySection from "../settings/DisplaySection.svelte";
  import FunctionsSection from "../settings/FunctionsSection.svelte";
  import GeneralSection from "../settings/GeneralSection.svelte";
  import ListeningSection from "../settings/ListeningSection.svelte";
  import MemorySection from "../settings/MemorySection.svelte";
  import ModelSection from "../settings/ModelSection.svelte";
  import PrivacySection from "../settings/PrivacySection.svelte";
  import UpdatesSection from "../settings/UpdatesSection.svelte";
  import type { ThemeChoice } from "../settings/theme.svelte";
  import VoiceSection from "../settings/VoiceSection.svelte";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import ListItem from "../ui/ListItem.svelte";
  import Frame from "./Frame.svelte";

  let {
    nav,
    section,
    plugin,
    folders = false,
    hud,
    send,
    theme,
    clock,
  }: {
    nav: Navigator;
    section: SettingsSection;
    /** The function whose page « Fonctions » opens on. */
    plugin?: PluginId;
    /** « Confidentialité » opens on the folders Jarvis may reach. */
    folders?: boolean;
    hud: HudState;
    send: Send;
    theme: ThemeChoice;
    clock: Clock;
  } = $props();

  /** Sections whose columns carry their own titles: the frame's is only read by a screen reader. */
  const OWN_TITLES = new Set<SettingsSection>(["model", "listening", "updates"]);
</script>

<Frame {nav} label={texts.nav.settings} title={texts.settings[section]} titleHidden={OWN_TITLES.has(section)}>
  {#snippet side()}
    {#each SETTINGS_SECTIONS as entry (entry)}
      <ListItem
        class="side-entry"
        aria-current={entry === section ? "page" : undefined}
        onclick={() => nav.open({ name: "settings", section: entry })}
      >
        {texts.settings[entry]}
      </ListItem>
    {/each}
  {/snippet}
  {#if section === "functions"}
    <FunctionsSection {hud} {send} {nav} opened={plugin} />
  {:else if section === "general"}
    <GeneralSection {hud} {send} {theme} />
  {:else if section === "display"}
    <DisplaySection {hud} {send} />
  {:else if section === "model"}
    <div class="columns">
      <ModelSection {hud} {send} />
      <VoiceSection {hud} {send} />
    </div>
  {:else if section === "listening"}
    <div class="columns">
      <ListeningSection {hud} {send} />
      <MemorySection {hud} {send} {clock} />
    </div>
  {:else if section === "privacy"}
    <PrivacySection {send} {nav} {folders} />
  {:else if section === "updates"}
    <UpdatesSection {hud} {send} />
  {/if}
</Frame>

<style>
  /* A group's title inside a section, as the mockup spaces it. */
  :global(.settings-sec) {
    margin: var(--space-24) 0 var(--space-8);
  }

  /* The mockup's two columns: the model, then the voice; the listening, then the memory. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, var(--size-column-lead)) minmax(0, 1fr);
    gap: var(--space-48);
    align-content: start;
    align-items: start;
  }

  /* A narrow window holds one column, the second part under the first. */
  @media (max-width: 1199px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--space-24);
    }
  }
</style>
