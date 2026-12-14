<script lang="ts">
  // A function's window over the full screen: the cards' frame (an accent
  // hairline on the scrim, two corners cut), the function's name in the
  // panels' title, and its page built by its plugin (`PluginFrame`). Its
  // title bar moves it with the mouse, its handle with the arrows; the
  // parent keeps it inside the full screen and keeps where it was left.
  // Escape or the cross closes it. A click in it brings it to the front.
  import type { Send } from "../bridge/send";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { texts } from "../texts";
  import FunctionIcon from "../ui/FunctionIcon.svelte";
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
    onmoved,
    onclose,
    onfront,
    onopen,
  }: {
    plugin: PluginInfo;
    /** Its top left corner in the full screen. */
    at: Point;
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
    /** The move ended: where it stopped is kept. */
    onmoved: () => void;
    onclose: () => void;
    onfront: () => void;
    /** Its page asks for a place of the HUD. */
    onopen: (place: Place) => void;
  } = $props();

  const titleId = $props.id();
  const name = $derived(plugin.manifest.plugin.name);
  /** Where the pointer grabbed the window, from its corner; `null` when it is not moving. */
  let grab: Point | null = $state(null);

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
    if (grab === null) return;
    grab = null;
    onmoved();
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
    onmoved();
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
  class="window"
  class:moving={grab !== null}
  role="dialog"
  tabindex="-1"
  aria-labelledby={titleId}
  style:left="{at.x}px"
  style:top="{at.y}px"
  style:width="{size.width}px"
  style:height="{size.height}px"
  {onkeydown}
  onpointerdowncapture={onfront}
  onfocusin={onfront}
>
  <!-- svelte-ignore a11y_no_static_element_interactions: the mouse's way; the handle is the keyboard's -->
  <header {onpointerdown} {onpointermove} {onpointerup} onpointercancel={onpointerup}>
    <button type="button" class="handle" aria-label={texts.functionWindow.move(name)} onkeydown={onhandlekeydown}>
      {#if plugin.manifest.plugin.icon !== undefined}<FunctionIcon icon={plugin.manifest.plugin.icon} />{/if}
    </button>
    <h2 id={titleId} class="title">{name}</h2>
    <button type="button" class="close" aria-label={texts.functionWindow.close(name)} onclick={onclose}>
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M6 6l12 12M18 6L6 18"></path></svg>
    </button>
  </header>
  <div class="page">
    <PluginFrame {plugin} {send} {listen} {lang} {appearance} {page} {onopen} />
  </div>
</div>

<style>
  /* The cards' frame (`ApprovalCard`, the help of `CornerActions`): an
     accent hairline and the scrim, the top left and bottom right corners
     cut, drawn on `::before` and `::after` so nothing focusable is clipped
     (WCAG 2.4.7). */
  .window {
    --clip-window: polygon(
      var(--chamfer-md) 0,
      100% 0,
      100% calc(100% - var(--chamfer-md)),
      calc(100% - var(--chamfer-md)) 100%,
      0 100%,
      0 var(--chamfer-md)
    );
    position: absolute;
    isolation: isolate;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    padding: var(--space-8) var(--space-18) var(--space-16);
    color: var(--color-text);
    filter: drop-shadow(var(--shadow-card));
    transition: opacity var(--duration-word) var(--ease-out);
  }

  @starting-style {
    .window {
      opacity: 0;
    }
  }

  .window::before,
  .window::after {
    content: "";
    position: absolute;
    z-index: -1;
    clip-path: var(--clip-window);
  }

  .window::before {
    inset: 0;
    background: var(--color-line-strong);
  }

  .window::after {
    inset: var(--stroke-hairline);
    background: var(--color-scrim);
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin: 0 calc(-1 * var(--space-10)) var(--space-12) calc(-1 * var(--space-12));
    padding-bottom: var(--space-4);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }

  .moving header {
    cursor: grabbing;
  }

  .title {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    color: var(--color-accent);
    font-family: var(--font-condensed);
    font-size: var(--text-section);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* `CornerActions`' icon buttons: the accent dimmed at rest, lit on
     hover or focus, a 44 px target around a 20 px drawing. */
  .handle,
  .close {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--target-min);
    height: var(--target-min);
    padding: calc((var(--target-min) - 20px) / 2);
    border: 0;
    background: transparent;
    color: rgb(var(--color-accent-rgb) / var(--icon-rest-alpha));
    cursor: inherit;
    transition: color var(--duration-switch) var(--ease-fade);
  }

  .close {
    cursor: pointer;
  }

  .handle:hover,
  .handle:focus-visible,
  .close:hover,
  .close:focus-visible {
    color: var(--color-accent);
  }

  .handle:focus-visible,
  .close:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset));
  }

  .close svg {
    width: 100%;
    height: 100%;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  .page {
    flex: 1;
    min-height: 0;
  }

  /* The page's frame would take the pointer from the move. */
  .moving .page {
    pointer-events: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .window {
      transition: none;
    }
  }
</style>
