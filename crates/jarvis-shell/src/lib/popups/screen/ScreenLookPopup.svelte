<script lang="ts">
  // « Regarder l'écran » (`PopupEcran`, JAR-162): the area chosen, the
  // toolbar under it, and Jarvis's answer in a card above the orb. Each
  // part reads the HUD's clock through its owner's times; the owner holds
  // the state the core reports (JAR-25 will) and acts on the callbacks.
  // Over the real screen this needs a transparent shell window above every
  // other (JAR-25); here it fills the window it is given.
  import PopupFrame from "../PopupFrame.svelte";
  import { frameMotion, type PopupTimes } from "../motion";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import LookToolbar from "./LookToolbar.svelte";
  import Selection from "./Selection.svelte";
  import type { LookMode } from "../../protocol/LookMode";
  import type { LookRect } from "../../protocol/LookRect";
  import type { ScreenExchange } from "../../protocol/ScreenExchange";

  /** The toolbar comes in this long after the area (`animation-delay: .4s`). */
  const TOOLBAR_DELAY_MS = 400;
  /** The toolbar sits this far under the area (`top: 490px` for an area ending at 470). */
  const TOOLBAR_GAP_PX = 20;

  interface Props {
    mode: LookMode;
    rect: LookRect;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** When the area was shown: the toolbar comes in after it. */
    shownAtMs: number;
    /** Since when Jarvis looks (the scan line runs); `null` while the user chooses or reads the answer. */
    lookingSinceMs: number | null;
    /** The answer and its card's times, kept while the card leaves. */
    card: { answer: ScreenExchange; times: PopupTimes } | null;
    reducedMotion: boolean;
    onmode: (mode: LookMode) => void;
    onlook: () => void;
    onsave: () => void;
    /** « Regarder ailleurs »: the card goes, the user chooses again. */
    onlookelsewhere: () => void;
    /** The card's close button or Escape. */
    onclose: () => void;
  }

  let {
    mode,
    rect,
    nowMs,
    shownAtMs,
    lookingSinceMs,
    card,
    reducedMotion,
    onmode,
    onlook,
    onsave,
    onlookelsewhere,
    onclose,
  }: Props = $props();

  const toolbarMotion = $derived(
    frameMotion({ openedAtMs: shownAtMs + TOOLBAR_DELAY_MS, closedAtMs: null }, nowMs, reducedMotion),
  );
  const looking = $derived(lookingSinceMs !== null);
  const cardMotion = $derived(card === null ? null : frameMotion(card.times, nowMs, reducedMotion));
</script>

<div class="overlay">
  <Selection {rect} {nowMs} {lookingSinceMs} {reducedMotion} />
  {#if toolbarMotion.present}
    <LookToolbar
      {mode}
      {looking}
      motion={toolbarMotion}
      left={rect.x}
      top={rect.y + rect.height + TOOLBAR_GAP_PX}
      {onmode}
      {onlook}
    />
  {/if}
  <p class="visually-hidden" role="status">{looking ? texts.popups.screen.lookingArea : ""}</p>
</div>

{#if card && cardMotion?.present}
  <PopupFrame
    placement="orb"
    tone="question"
    title={card.answer.question}
    privacy={texts.popups.screen.privacy}
    motion={cardMotion}
    {onclose}
  >
    <p class="answer">{card.answer.answer}</p>
    <div class="actions">
      <Button onclick={onsave}>{texts.popups.screen.save}</Button>
      <Button onclick={onlookelsewhere}>{texts.popups.screen.lookElsewhere}</Button>
    </div>
  </PopupFrame>
{/if}

<style>
  .overlay {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  .answer {
    margin: 0;
    font-size: var(--text-heading);
    line-height: 1.55;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin-top: var(--space-14);
  }
</style>
