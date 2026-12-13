<script lang="ts">
  // A plugin's window page, in a sandboxed frame: scripts only, an opaque
  // origin, so it reaches neither the HUD's page nor its IPC, and its own
  // CSP from the shell. It speaks to the HUD through `postMessage` alone:
  // its `tool.run` go to the core with its plugin's id set here, and it
  // hears the events of its own calls (`host.ts`).
  import { onDestroy, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { currentKeySystem } from "../platform";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { texts } from "../texts";
  import { EventFilter, PAGE_ORIGIN, pageUrl, readRequest, runCommand, themeOf, type ToPage } from "./host";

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
  const filter = untrack(() => new EventFilter(plugin.manifest.plugin.id));

  function post(message: ToPage): void {
    // An opaque origin cannot be named: the message goes to this frame's
    // window only.
    frame?.contentWindow?.postMessage(message, "*");
  }

  function hello(): void {
    post({ type: "jarvis.hello", lang, theme: themeOf(document.documentElement) });
  }

  async function onmessage(event: MessageEvent): Promise<void> {
    if (frame === undefined || event.source !== frame.contentWindow || event.origin !== PAGE_ORIGIN) return;
    const request = readRequest(plugin, event.data);
    if (request === null) {
      const id = (event.data as { requestId?: unknown } | null)?.requestId;
      if (typeof id === "number") post({ type: "jarvis.outcome", requestId: id, outcome: null });
      return;
    }
    filter.asked();
    let outcome: CommandOutcome | null = null;
    try {
      outcome = await send(runCommand(plugin.manifest.plugin.id, request));
    } catch (e: unknown) {
      console.warn("tool.run did not reach the core", e);
    }
    // The answer first, then the events of its turn held while the HUD awaited it.
    const held = filter.answered(outcome);
    post({ type: "jarvis.outcome", requestId: request.requestId, outcome });
    for (const event of held) post({ type: "jarvis.event", event });
  }

  const stop = untrack(() =>
    listen((envelope) => {
      if (loaded && filter.admits(envelope)) post({ type: "jarvis.event", event: envelope });
    }),
  );
  onDestroy(stop);

  $effect(() => {
    void appearance;
    void lang;
    if (loaded) untrack(hello);
  });
</script>

<svelte:window onmessage={(event) => void onmessage(event)} />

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
