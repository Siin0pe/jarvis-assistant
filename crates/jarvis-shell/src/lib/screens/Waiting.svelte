<script lang="ts">
  // What Jarvis holds for the user while the settings or the history are
  // open, at the bottom right, one thing at a time: the approval card
  // (leaving the focus to a filled text field or a shortcut being recorded),
  // else the newest of the core's notices (with a plugin's buttons, without
  // the update's own notice), else a line for a turn that started or answered
  // while the screen was open, with « Voir la réponse » leading to the full
  // screen directly.
  import { tick, untrack } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import type { Send } from "../bridge/send";
  import { endingOf, type TurnEnding } from "../fullscreen/answer/ending";
  import type { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN } from "../nav/screen";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import { isRunning, type TurnView } from "../stores/hud";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import { stopHeldEnter } from "../ui/held";

  let {
    store,
    nav,
    send,
  }: {
    store: HudStore;
    nav: Navigator;
    send: Send;
  } = $props();

  // A turn already ended when the settings or history opened was already
  // seen on the full screen; a turn still running, or any turn that starts
  // afterwards, is shown.
  const seen: TurnView | null = untrack(() => {
    const current = store.state.turn;
    if (current === null) return null;
    // `isRunning` is a `turn is TurnView` guard, so checking a copy keeps `current` typed.
    const check: TurnView | null = current;
    return isRunning(check) ? null : current;
  });

  function alreadySeen(turn: TurnView): boolean {
    if (seen === null) return false;
    return turn === seen || (seen.id !== null && turn.id === seen.id);
  }

  function lineOf(turn: TurnView | null): TurnEnding | null {
    if (turn === null || alreadySeen(turn)) return null;
    const ending = endingOf(turn);
    if (ending?.failed) return ending;
    if (turn.text.trim() === "") return null;
    if (ending !== null) return ending;
    return { text: isRunning(turn) ? texts.answer.answering : texts.answer.answered, failed: false };
  }

  const turn = $derived(store.state.turn);
  const line = $derived(lineOf(turn));
  let cardUnfocused = $state(false);
  let cardDrawn = $state(false);
  const asking = $derived((turn?.permission ?? null) !== null);
  const waitingAnnounced = $derived(cardUnfocused && asking);

  // What the card covers leaves the page, so the card cannot give the focus
  // back to it: the same button takes it once it is back.
  let bottom: HTMLElement | undefined;
  let held: { card: string; button: number } | null = null;

  /** A notice by its id, the answer line by its class: their words may move on. */
  function nameOf(card: Element): string {
    return card.getAttribute("data-notice") ?? "answer";
  }

  /** The Enter that answered the card, still held, presses nothing here. */
  function ignoreHeldEnter(element: HTMLElement): () => void {
    element.addEventListener("keydown", stopHeldEnter, true);
    return () => element.removeEventListener("keydown", stopHeldEnter, true);
  }

  $effect.pre(() => {
    if (!asking) return;
    const focused = document.activeElement;
    const card = focused?.closest(".notice, .answer");
    if (!(focused instanceof HTMLButtonElement) || !card || !bottom?.contains(card)) return;
    held = { card: nameOf(card), button: [...card.querySelectorAll("button")].indexOf(focused) };
  });

  $effect(() => {
    if (asking || cardDrawn || held === null) return;
    const { card, button } = held;
    held = null;
    // What was covered is back in the page only once this update is drawn.
    void tick().then(() => {
      if (document.activeElement !== document.body) return;
      const back = [...(bottom?.querySelectorAll(".notice, .answer") ?? [])].find((shown) => nameOf(shown) === card);
      back?.querySelectorAll("button")[button]?.focus({ preventScroll: true });
    });
  });
</script>

<div class="waiting">
  <div class="bottom" bind:this={bottom} {@attach ignoreHeldEnter}>
    <!-- Kept mounted under a card: the live region reads the notice once the card left. -->
    <NoticeStack notices={cardDrawn ? [] : store.state.notices} {send} actions line />
    <div class="approval">
      <Approval
        {store}
        {send}
        keepTypingFocus
        onunfocused={(value) => (cardUnfocused = value)}
        ondrawn={(value) => (cardDrawn = value)}
      />
    </div>
    <div class="status" role="status">
      {#if waitingAnnounced}
        <span class="visually-hidden">{texts.approval.waiting}</span>
      {/if}
      {#if line !== null && !cardDrawn && store.state.notices.length === 0}
        <Card class="answer" failed={line.failed} enter={false}>
          <p class="text text-body">{line.text}</p>
          <Button variant="quiet" onclick={() => nav.open(FULLSCREEN)}>{texts.answer.show}</Button>
        </Card>
      {/if}
    </div>
  </div>
</div>

<style>
  /* No box of its own: a fixed one would hold the card's `z-index` under the answer frame. */
  .waiting {
    display: contents;
    pointer-events: none;
  }

  /* Over the screen's own text: the count needs a face to be read. */
  .bottom :global(.notices > .more) {
    padding: 0 var(--space-4);
    background: var(--panel-solid);
  }

  .bottom {
    position: fixed;
    right: var(--edge-x);
    bottom: var(--edge-y);
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    max-width: calc(100% - 2 * var(--edge-x));
  }

  .bottom :global(.notice),
  .approval,
  .status :global(.answer) {
    pointer-events: auto;
  }

  /* Over the answer frame (`PopupFrame`). */
  .bottom:has(.approval:not(:empty)) {
    z-index: var(--layer-approval);
  }

  .approval:empty {
    display: none;
  }

  .status :global(.answer) {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }

  .text {
    margin: 0;
    color: var(--color-text);
  }

  :global(.answer.failed) .text {
    color: var(--color-danger);
  }
</style>
