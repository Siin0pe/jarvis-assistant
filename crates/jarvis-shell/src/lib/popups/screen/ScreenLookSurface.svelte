<script lang="ts">
  // The screen look a plugin shows (JAR-22): the area it looked at, dimmed
  // around by `Selection`, and the card above the orb with the question and
  // the answer the core sent. The plugin has already looked: no toolbar and
  // no « Regarder » here, only what it found.
  import type { LookMode } from "../../protocol/LookMode";
  import type { LookRect } from "../../protocol/LookRect";
  import type { ScreenExchange } from "../../protocol/ScreenExchange";
  import { texts } from "../../texts";
  import PopupFrame from "../PopupFrame.svelte";
  import type { FrameMotion } from "../motion";
  import Selection from "./Selection.svelte";

  interface Props {
    mode: LookMode;
    area: LookRect;
    /** The question and the answer; `null` while the plugin has not sent one. */
    exchange: ScreenExchange | null;
    motion: FrameMotion;
    /** The HUD's clock, in ms. */
    nowMs: number;
    reducedMotion: boolean;
    privacy: string | null;
    onclose: () => void;
  }

  let { mode, area, exchange, motion, nowMs, reducedMotion, privacy, onclose }: Props = $props();
</script>

<div class="overlay">
  <Selection rect={area} {nowMs} lookingSinceMs={null} {reducedMotion} />
</div>

<PopupFrame
  placement="orb"
  tone={exchange === null ? "title" : "question"}
  title={exchange?.question ?? texts.popups.screen.title}
  {privacy}
  {motion}
  {onclose}
>
  {#if exchange === null}
    <p class="answer">{texts.popups.screen.lookingArea}</p>
  {:else}
    <p class="answer">{exchange.answer}</p>
  {/if}
  <p class="mode">{texts.popups.screen.modes[mode]}</p>
</PopupFrame>

<style>
  /* The area only dims and outlines the screen; no click is its own. */
  .overlay {
    position: fixed;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }

  .answer {
    margin: 0;
    font-size: var(--text-heading);
    line-height: 1.55;
  }

  .mode {
    margin: var(--space-14) 0 0;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }
</style>
