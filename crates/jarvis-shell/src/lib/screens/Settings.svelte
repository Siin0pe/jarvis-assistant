<script lang="ts">
  // The settings' frame (JAR-136): one entry per section, as the mockup
  // orders them. Each section's content comes with its ticket (JAR-150 for
  // the model, then the others).
  import type { Navigator } from "../nav/navigator.svelte";
  import { focusOnMount } from "../nav/focus";
  import { SETTINGS_SECTIONS, type SettingsSection } from "../nav/screen";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let { nav, section }: { nav: Navigator; section: SettingsSection } = $props();
</script>

<Frame {nav} label={texts.nav.settings}>
  {#snippet side()}
    <p class="side-title">{texts.nav.settings}</p>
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
  <h1 class="text-title" tabindex="-1" use:focusOnMount>{texts.settings[section]}</h1>
  <p class="muted">{texts.screens.notYet}</p>
</Frame>

<style>
  h1 {
    margin: 0;
  }

  .muted {
    margin: var(--space-8) 0 0;
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }
</style>
