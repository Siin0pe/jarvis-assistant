<script lang="ts">
  // A function's window over the full screen: the window frame and its
  // brackets, the HUD's window header with the function's name, and its page
  // built by its plugin (`PluginFrame`). It is as high as the page's content,
  // `size` at most, past which the page scrolls. The header moves it with the
  // mouse, its handle beside the cross with the arrows; the parent keeps it
  // inside the full screen. Escape or the cross closes it. A click in it
  // brings it to the front.
  import { localized } from "../localized";
  import type { Send } from "../bridge/send";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { texts } from "../texts";
  import FunctionIcon from "../ui/FunctionIcon.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import WindowHeader from "../ui/WindowHeader.svelte";
  import PluginFrame from "./PluginFrame.svelte";
  import type { Place } from "./host";
  import { KEY_STEP, type Point, type Size } from "./place";

  let {
    plugin,
    at,
    size,
    send,
    listen,
    lang,
    appearance,
    page,
    onmove,
    onnudge,
    onheight,
    onclose,
    onfront,
    onopen,
  }: {
    plugin: PluginInfo;
    /** Its top left corner in the full screen. */
    at: Point;
    /** Its width, and the height it may reach. */
    size: Size;
    send: Send;
    /** Hears the core's events until the returned function is called. */
    listen: (listener: (envelope: EventEnvelope) => void) => () => void;
    lang: string;
    /** The theme drawn, which the page follows. */
    appearance: string;
    /** Where the page is served, when not the shell's scheme (the demo). */
    page?: (plugin: PluginInfo) => string | null;
    /** Asks for the window at this corner while it moves. */
    onmove: (to: Point) => void;
    /** Asks for the window moved by this much: an arrow key. */
    onnudge: (by: Point) => void;
    /** The height it is drawn at, 0 while hidden. */
    onheight: (height: number) => void;
    onclose: () => void;
    onfront: () => void;
    /** Its page asks for a place of the HUD. */
    onopen: (place: Place) => void;
  } = $props();

  const titleId = $props.id();
  const name = $derived(localized(plugin.manifest.plugin.name, lang));
  /** Where the pointer grabbed the window, from its corner; `null` when it is not moving. */
  let grab: Point | null = $state(null);
  /** The height of the page's content; `null` until the page says it. */
  let content: number | null = $state(null);
  let drawn = $state(0);
  $effect(() => onheight(drawn));

  function onpointerdown(event: PointerEvent): void {
    if (event.button !== 0 || (event.target as Element).closest(".close") !== null) return;
    event.preventDefault();
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
    grab = { x: event.clientX - at.x, y: event.clientY - at.y };
    onfront();
  }

  function onpointermove(event: PointerEvent): void {
    if (grab !== null) onmove({ x: event.clientX - grab.x, y: event.clientY - grab.y });
  }

  function onpointerup(): void {
    grab = null;
  }

  const ARROWS: Record<string, Point> = {
    ArrowLeft: { x: -1, y: 0 },
    ArrowRight: { x: 1, y: 0 },
    ArrowUp: { x: 0, y: -1 },
    ArrowDown: { x: 0, y: 1 },
  };

  function onhandlekeydown(event: KeyboardEvent): void {
    const arrow = ARROWS[event.key];
    if (arrow === undefined) return;
    event.preventDefault();
    onnudge({ x: arrow.x * KEY_STEP, y: arrow.y * KEY_STEP });
  }

  function onkeydown(event: KeyboardEvent): void {
    // The window closes first; the full screen's Escape (reduce) waits.
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    onclose();
  }
</script>

<div
  class="window frame-window bracketed"
  class:moving={grab !== null}
  role="dialog"
  tabindex="-1"
  aria-labelledby={titleId}
  style:left="{at.x}px"
  style:top="{at.y}px"
  style:width="{size.width}px"
  style:height={content === null ? `${size.height}px` : undefined}
  style:max-height="{size.height}px"
  bind:offsetHeight={drawn}
  {onkeydown}
  onpointerdowncapture={onfront}
  onfocusin={onfront}
>
  <WindowHeader
    title={name}
    {titleId}
    eyebrow={texts.functionWindow.eyebrow}
    close={{ label: texts.functionWindow.close(name), onclick: onclose }}
    {onpointerdown}
    {onpointermove}
    {onpointerup}
    onpointercancel={onpointerup}
  >
    {#snippet actions()}
      <IconButton class="handle" size="small" label={texts.functionWindow.move(name)} onkeydown={onhandlekeydown}>
        <FunctionIcon svg={plugin.iconSvg ?? null} />
      </IconButton>
    {/snippet}
  </WindowHeader>
  <div class="page" class:fitted={content !== null} style:flex-basis={content === null ? undefined : `${content}px`}>
    <PluginFrame {plugin} {send} {listen} {lang} {appearance} {page} {onopen} {onclose} onheight={(height) => (content = height)} />
  </div>
</div>

<style>
  .window {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    padding: var(--space-24);
    color: var(--color-text);
    transition: opacity var(--duration-word) var(--ease-out);
  }

  @starting-style {
    .window {
      opacity: 0;
    }
  }

  .window > :global(header) {
    cursor: grab;
    touch-action: none;
    user-select: none;
  }

  .moving > :global(header) {
    cursor: grabbing;
  }

  /* The handle is grabbed as the header it sits in. */
  .window :global(.handle) {
    cursor: inherit;
  }

  .page {
    flex: 1 1 auto;
    min-height: 0;
  }

  /* With the content's height for its basis, it only shrinks. */
  .page.fitted {
    flex-grow: 0;
  }

  /* The page's frame would take the pointer from the move. */
  .moving .page {
    pointer-events: none;
  }
</style>
