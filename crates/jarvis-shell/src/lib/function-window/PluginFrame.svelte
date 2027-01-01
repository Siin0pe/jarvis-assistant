<script lang="ts">
  // A plugin's window page, in a sandboxed frame: scripts only, an opaque
  // origin, so it reaches neither the HUD's page nor its IPC, and its own
  // CSP from the shell. It speaks to the HUD through `postMessage` alone:
  // its calls go to the core with its plugin's id set here, each answered
  // once, and it hears when its plugin's data may have changed (`host.ts`).
  // The frame takes the HUD's colour scheme, and the page its look with it
  // (`hello`); the frame stays hidden, and says it loads (`aria-busy`),
  // until the page says it took it (`ready`).
  import { localized } from "../localized";
  import { onDestroy, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { currentKeySystem } from "../platform";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { texts } from "../texts";
  import {
    heightOf,
    isClose,
    isReady,
    lookOf,
    PAGE_ORIGIN,
    pageUrl,
    placeOf,
    themeOf,
    WINDOW_API,
    WindowHost,
    type Place,
    type ToPage,
  } from "./host";

  let {
    plugin,
    send,
    listen,
    lang,
    appearance,
    page = (plugin: PluginInfo) => pageUrl(plugin, currentKeySystem()),
    onopen = () => {},
    onheight = () => {},
    onclose = () => {},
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
    /** The page asks for a place of the HUD (`open`). */
    onopen?: (place: Place) => void;
    /** The page says how high its content is. */
    onheight?: (height: number) => void;
    /** Escape was pressed in the page. */
    onclose?: () => void;
  } = $props();

  let frame: HTMLIFrameElement | undefined = $state();
  let loaded = $state(false);
  let ready = $state(false);
  const src = $derived(page(plugin));

  function post(message: ToPage): void {
    // An opaque origin cannot be named: the message goes to this frame's
    // window only.
    frame?.contentWindow?.postMessage(message, "*");
  }

  const host = untrack(() => new WindowHost(plugin, send, post));

  function hello(): void {
    if (frame !== undefined) post({ type: "hello", api: WINDOW_API, lang, ...lookOf(frame) });
  }

  // The sizes follow the window: the page takes their values again, with no
  // `hello`, which would rebuild its lists and lose the focus in them.
  function onresize(): void {
    if (frame !== undefined && loaded) post({ type: "theme", theme: themeOf(frame) });
  }

  function onmessage(event: MessageEvent): void {
    if (frame === undefined || event.source !== frame.contentWindow || event.origin !== PAGE_ORIGIN) return;
    if (isReady(event.data)) {
      ready = true;
      return;
    }
    const height = heightOf(event.data);
    if (height !== null) {
      onheight(height);
      return;
    }
    // Only while the frame has the focus, which a click in the page gives
    // it: a page never moves the HUD nor closes its window on its own.
    const focused = document.activeElement === frame;
    if (isClose(event.data)) {
      if (focused) onclose();
      return;
    }
    const place = placeOf(event.data);
    if (place === null) void host.onPage(event.data);
    else if (focused) onopen(place);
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

<svelte:window {onmessage} {onresize} />

{#if src !== null}
  <iframe
    bind:this={frame}
    {src}
    title={texts.functionWindow.frame(localized(plugin.manifest.plugin.name, lang))}
    sandbox="allow-scripts"
    referrerpolicy="no-referrer"
    class:ready
    aria-busy={ready ? undefined : "true"}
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
    visibility: hidden;
  }

  iframe.ready {
    visibility: visible;
  }
</style>
