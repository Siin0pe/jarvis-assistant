<script lang="ts">
  // A plugin's window page, in a sandboxed frame: scripts only, an opaque
  // origin, so it reaches neither the HUD's page nor its IPC, and its own
  // CSP from the shell. It speaks to the HUD through `postMessage` alone:
  // its calls go to the core with its plugin's id set here, each answered
  // once, and it hears when its plugin's data may have changed (`host.ts`).
  import { onDestroy, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { currentKeySystem } from "../platform";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { texts } from "../texts";
  import { PAGE_ORIGIN, pageUrl, themeOf, WINDOW_API, WindowHost, type ToPage } from "./host";

  let {
    plugin,
    send,
    listen,
    lang,
    appearance,
    page = (plugin: PluginInfo) => pageUrl(plugin, currentKeySystem()),
  }: {
    plugin: PluginInfo;
    send: Send;
    /** Hears the core's events until the returned function is called. */
    listen: (listener: (envelope: EventEnvelope) => void) => () => void;
    lang: string;
    /** The theme drawn: a change sends the page its new look. */
    appearance: string;
    /** Where the page is served: the shell's scheme; the demo's server in a demo. */
    page?: (plugin: PluginInfo) => string | null;
  } = $props();

  let frame: HTMLIFrameElement | undefined = $state();
  let loaded = $state(false);
  const src = $derived(page(plugin));

  function post(message: ToPage): void {
    // An opaque origin cannot be named: the message goes to this frame's
    // window only.
    frame?.contentWindow?.postMessage(message, "*");
  }

  const host = untrack(() => new WindowHost(plugin, send, post));

  function hello(): void {
    post({ type: "hello", api: WINDOW_API, lang, theme: themeOf(document.documentElement) });
  }

  function onmessage(event: MessageEvent): void {
    if (frame === undefined || event.source !== frame.contentWindow || event.origin !== PAGE_ORIGIN) return;
    void host.onPage(event.data);
  }

  const stop = untrack(() => listen((envelope) => host.onEvent(envelope)));
  onDestroy(() => {
    stop();
    host.close();
  });

  $effect(() => {
    void appearance;
    void lang;
    if (loaded) untrack(hello);
  });
</script>

<svelte:window {onmessage} />

{#if src !== null}
  <iframe
    bind:this={frame}
    {src}
    title={texts.functionWindow.frame(plugin.manifest.plugin.name)}
    sandbox="allow-scripts"
    referrerpolicy="no-referrer"
    onload={() => (loaded = true)}
  ></iframe>
{/if}

<style>
  iframe {
    display: block;
    width: 100%;
    height: 100%;
    border: 0;
    background: transparent;
    color-scheme: normal;
  }
</style>
