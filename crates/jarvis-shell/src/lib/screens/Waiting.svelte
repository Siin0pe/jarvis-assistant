<script lang="ts">
  // What Jarvis holds for the user while the settings or the history are
  // open: the core's notices (with a plugin's buttons, without the update's
  // own notice), the approval card (leaving the focus to a filled text field
  // or a shortcut being recorded), and a line for a turn that started or
  // answered while the screen was open, with « Voir la réponse » leading to
  // the full screen directly.
  import { untrack } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import type { Send } from "../bridge/send";
  import type { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN } from "../nav/screen";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import { isRunning, type TurnView } from "../stores/hud";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";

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

  interface AnswerLine {
    text: string;
    failed: boolean;
  }

  function lineOf(turn: TurnView | null): AnswerLine | null {
    if (turn === null || alreadySeen(turn)) return null;
    if (turn.status === "failed") return { text: texts.answer.failed, failed: true };
    if (turn.text.trim() === "") return null;
    if (turn.status === "interrupted") return { text: texts.answer.interrupted, failed: false };
    return { text: isRunning(turn) ? texts.answer.answering : texts.answer.answered, failed: false };
  }

  const turn = $derived(store.state.turn);
  const line = $derived(lineOf(turn));
  let cardUnfocused = $state(false);
  const waitingAnnounced = $derived(cardUnfocused && (turn?.permission ?? null) !== null);
</script>

<div class="waiting">
  <div class="top">
    <NoticeStack notices={store.state.notices} {send} actions />
  </div>
  <div class="bottom">
    <div class="approval"><Approval {store} {send} keepTypingFocus onunfocused={(value) => (cardUnfocused = value)} /></div>
    <div class="status" role="status">
      {#if waitingAnnounced}
        <span class="visually-hidden">{texts.approval.waiting}</span>
      {/if}
      {#if line !== null}
        <div class="answer" class:failed={line.failed}>
          <p class="text">{line.text}</p>
          <Button size="compact" onclick={() => nav.open(FULLSCREEN)}>{texts.answer.show}</Button>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .waiting {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }

  .top {
    position: absolute;
    top: var(--space-28);
    right: var(--space-28);
  }

  .bottom {
    position: absolute;
    right: var(--space-28);
    bottom: var(--space-28);
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    max-width: calc(100% - 2 * var(--space-28));
  }

  .top,
  .approval,
  .answer {
    pointer-events: auto;
  }

  .approval:empty {
    display: none;
  }

  .approval:not(:empty) + .status .answer {
    margin-top: var(--space-12);
  }

  .answer {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    padding: var(--space-10) var(--space-12) var(--space-10) var(--space-16);
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid var(--color-line);
    border-left: 2px solid var(--color-accent);
    box-shadow: var(--shadow-card);
  }

  .answer.failed {
    border-color: var(--color-danger-line);
    border-left-color: var(--color-danger);
  }

  .text {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text);
  }

  .answer.failed .text {
    color: var(--color-danger);
  }
</style>
