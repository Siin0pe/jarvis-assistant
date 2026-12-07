<script lang="ts">
  // The settings (JAR-136 frame, JAR-150 content): one entry per section, as
  // the mockup orders them. « Modèle et voix » holds the model choice; the
  // voice column and the other sections say which ticket brings them.
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import { SETTINGS_SECTIONS, type SettingsSection } from "../nav/screen";
  import Missing from "../settings/Missing.svelte";
  import ModelSection from "../settings/ModelSection.svelte";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let {
    nav,
    section,
    hud,
    send,
  }: { nav: Navigator; section: SettingsSection; hud: HudState; send: Send } = $props();
</script>

<Frame {nav} label={texts.nav.settings} title={texts.settings[section]} titleHidden={section === "model"}>
  {#snippet side()}
    {#each SETTINGS_SECTIONS as entry (entry)}
      <button
        type="button"
        aria-current={entry === section ? "page" : undefined}
        onclick={() => nav.open({ name: "settings", section: entry })}
      >
        {texts.settings[entry]}
      </button>
    {/each}
  {/snippet}
  {#if section === "model"}
    <div class="columns">
      <ModelSection {hud} {send} />
      <section aria-labelledby="voice-title">
        <h2 id="voice-title" class="text-title">{texts.model.voiceTitle}</h2>
        <Missing text={texts.missing.voice} />
      </section>
    </div>
  {:else}
    <Missing text={texts.missing[section]} />
  {/if}
</Frame>

<style>
  /* The mockup's two columns: the model, then the voice. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: var(--space-56);
    align-content: start;
  }

  h2 {
    margin: 0;
  }
</style>
