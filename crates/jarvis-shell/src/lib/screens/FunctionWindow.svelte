<script lang="ts">
  // A function's window, in the frame of the settings and the history: its
  // side lists the functions that have a window, and the content is the
  // function's own page, built by its plugin (`PluginFrame`). Escape and
  // « Revenir à Jarvis » go back to the full screen, as from the other two.
  import { untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { loadPlugins, windowed } from "../fullscreen/edges/functions";
  import PluginFrame from "../function-window/PluginFrame.svelte";
  import type { Navigator } from "../nav/navigator.svelte";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let {
    nav,
    plugin,
    hud,
    send,
    listen,
    appearance,
    page,
  }: {
    nav: Navigator;
    /** The function whose window is open. */
    plugin: PluginId;
    hud: HudState;
    send: Send;
    /** Hears the core's events until the returned function is called. */
    listen: (listener: (envelope: EventEnvelope) => void) => () => void;
    /** The theme drawn, which the page follows. */
    appearance: string;
    /** Where the pages are served, when not the shell's scheme (the demo). */
    page?: (plugin: PluginInfo) => string | null;
  } = $props();

  let listed: PluginInfo[] | null = $state(null);
  void untrack(() => loadPlugins(send)).then((plugins) => (listed = plugins));

  const windows = $derived(windowed(listed ?? [], hud.plugins));
  const open = $derived(windows.find((p) => p.manifest.plugin.id === plugin) ?? null);
  const lang = $derived(hud.settings?.language ?? "fr");
</script>

<Frame {nav} label={texts.functionWindow.side} title={open?.manifest.plugin.name}>
  {#snippet side()}
    {#each windows as entry (entry.manifest.plugin.id)}
      <button
        type="button"
        class="side-entry"
        aria-current={entry.manifest.plugin.id === plugin ? "page" : undefined}
        onclick={() => nav.open({ name: "function", plugin: entry.manifest.plugin.id })}
      >
        {entry.manifest.plugin.name}
      </button>
    {/each}
  {/snippet}
  {#if open !== null}
    <div class="page">
      {#key open.manifest.plugin.id}
        <PluginFrame plugin={open} {send} {listen} {lang} {appearance} {page} />
      {/key}
    </div>
  {:else if listed !== null}
    <p class="text-body">{texts.functionWindow.unavailable}</p>
  {/if}
</Frame>

<style>
  .page {
    height: calc(100% - var(--space-56));
    margin-top: var(--space-24);
  }
</style>
