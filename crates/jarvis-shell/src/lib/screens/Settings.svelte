<script lang="ts">
  // The settings (JAR-136 frame, JAR-150 content): one entry per section, as
  // the mockup orders them. « Fonctions » holds the plugins and the light
  // theme (JAR-154), « Modèle et voix » the model choice and the voice
  // (JAR-151), « Écoute et mémoire » the listening commands (JAR-152),
  // « Autorisations » and « Confidentialité » come with JAR-155; the memory
  // column and the other sections say which ticket brings them.
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import { SETTINGS_SECTIONS, type SettingsSection } from "../nav/screen";
  import FunctionsSection from "../settings/FunctionsSection.svelte";
  import Missing from "../settings/Missing.svelte";
  import ListeningSection from "../settings/ListeningSection.svelte";
  import ModelSection from "../settings/ModelSection.svelte";
  import PermissionsSection from "../settings/PermissionsSection.svelte";
  import PrivacySection from "../settings/PrivacySection.svelte";
  import type { ThemeChoice } from "../settings/theme.svelte";
  import VoiceSection from "../settings/VoiceSection.svelte";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let {
    nav,
    section,
    hud,
    send,
    theme,
  }: { nav: Navigator; section: SettingsSection; hud: HudState; send: Send; theme: ThemeChoice } = $props();

  /** Sections whose columns carry their own titles: the frame's is only read by a screen reader. */
  const OWN_TITLES = new Set<SettingsSection>(["model", "listening", "permissions", "privacy"]);
</script>

<Frame {nav} label={texts.nav.settings} title={texts.settings[section]} titleHidden={OWN_TITLES.has(section)}>
  {#snippet side()}
    {#each SETTINGS_SECTIONS as entry (entry)}
      <button
        type="button"
        class="side-entry"
        aria-current={entry === section ? "page" : undefined}
        onclick={() => nav.open({ name: "settings", section: entry })}
      >
        {texts.settings[entry]}
      </button>
    {/each}
  {/snippet}
  {#if section === "functions"}
    <FunctionsSection {hud} {send} {theme} />
  {:else if section === "model"}
    <div class="columns">
      <ModelSection {hud} {send} />
      <VoiceSection {hud} {send} />
    </div>
  {:else if section === "listening"}
    <div class="columns even">
      <ListeningSection {hud} {send} />
      <section aria-labelledby="memory-title">
        <h2 id="memory-title" class="text-title">{texts.listening.memoryTitle}</h2>
        <Missing text={texts.missing.memory} />
      </section>
    </div>
  {:else if section === "permissions"}
    <PermissionsSection {send} />
  {:else if section === "privacy"}
    <PrivacySection {send} {nav} />
  {:else}
    <Missing text={texts.missing[section]} />
  {/if}
</Frame>

<style>
  /* The mockup's two columns: the model, then the voice; the listening, then the memory. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: var(--space-56);
    align-content: start;
  }

  .columns.even {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }

  h2 {
    margin: 0;
  }
</style>
