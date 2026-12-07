<script lang="ts">
  // `?demo=settings[&t=<ms>]`: the settings' « Modèle et voix » section
  // while the `profile_switch` stream of `jarvis-protocol` replays a switch
  // from the standard profile to the light one; commands are answered by
  // `demoSend`. `?demo=settings_missing` opens « Fonctions », a section whose
  // core does not exist yet. Dev only (JAR-150).
  import { onDestroy } from "svelte";
  import type { SettingsSection } from "../nav/screen";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { startDemo } from "./start";

  let { section = "model" }: { section?: SettingsSection } = $props();

  let store: HudStore | null = $state(null);
  let stop = () => {};

  // The orb is not part of this demo: the settings never reduce.
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {} };

  void (async () => {
    const params = parseDemoParams(location.search);
    if (params === null) return;
    const started = await startDemo({ ...params, name: "profile_switch" });
    if (started.kind !== "replay") return;
    stop = started.stop;
    store = started.store;
  })();

  onDestroy(() => stop());
</script>

{#if store !== null}
  <MainWindow hud={store.state} send={demoSend} {windows} screen={{ name: "settings", section }} />
{/if}
