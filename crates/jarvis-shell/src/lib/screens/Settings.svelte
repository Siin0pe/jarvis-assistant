<script lang="ts">
  // The settings' frame (JAR-136): one entry per section, as the mockup
  // orders them. Each section's content comes with its ticket (JAR-150 for
  // the model, then the others).
  import type { Navigator } from "../nav/navigator.svelte";
  import { SETTINGS_SECTIONS, type SettingsSection } from "../nav/screen";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let { nav, section }: { nav: Navigator; section: SettingsSection } = $props();
</script>

<Frame {nav} label={texts.nav.settings} title={texts.settings[section]}>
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
</Frame>
