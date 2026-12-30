<script lang="ts">
  // The reduced window's reply box, above the orb: shows the request (omitted
  // for Jarvis's own notices) and the names of its files, the received answer
  // as plain text without voice pacing (`shownText`, never `{@html}`), any
  // interrupted or failed ending in a `role="status"` region, and « Fermer ».
  //
  // Shown only for a turn running or seen while the reduced window is visible
  // (`store.listen` catches short turns that start and finish in one batch,
  // before any `$effect` runs), or still spoken aloud when the window appears.
  // Hidden while an approval card is open, reopened by « répète » spoken under
  // a fresh speech id, and forgotten when the window hides. Never takes focus.
  import { untrack } from "svelte";
  import { endingOf } from "../fullscreen/answer/ending";
  import { Follow, atBottom } from "../fullscreen/answer/follow";
  import { filesOf, requestOf } from "../fullscreen/answer/request";
  import { ANSWER_LINES, REQUEST_LINES } from "../fullscreen/answer/size";
  import { shownText } from "../stores/answer";
  import { isRunning, type TurnView } from "../stores/hud";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import FileChips from "../ui/FileChips.svelte";

  let {
    store,
    visible = true,
    onclose,
  }: {
    /** The core's state. */
    store: HudStore;
    /** `false` while the reduced window is hidden: kept and closed turns are forgotten. */
    visible?: boolean;
    /** The user closed the box: the focus its button held needs a new home. */
    onclose?: () => void;
  } = $props();

  /** A turn lived while the bubble was visible, kept once it ends. */
  let kept: TurnView | null = $state(null);
  /** A turn the user closed with « Fermer »: its later pieces never reopen it. */
  let dismissed: TurnView | null = $state(null);

  function sameTurn(a: TurnView | null, b: TurnView | null): boolean {
    if (a === null || b === null) return false;
    return a === b || (a.id !== null && a.id === b.id);
  }

  $effect(() => {
    if (!visible) {
      kept = null;
      dismissed = null;
      return;
    }
    const current = untrack(() => store.state.turn);
    if (current !== null) {
      const speakingCurrent = untrack(
        () =>
          store.state.speaking.value &&
          store.state.speechTurn !== null &&
          store.state.speechTurn === current.id,
      );
      if (speakingCurrent || isRunning(current)) kept = current;
    }
    return store.listen((envelope) => {
      const currentTurn = store.state.turn;
      if (currentTurn === null) return;
      const { event, turnId } = envelope;
      if (event.type.startsWith("turn.") && turnId === currentTurn.id) {
        kept = currentTurn;
        if (!sameTurn(currentTurn, dismissed)) dismissed = null;
        return;
      }
      // « répète » speaks the last answer under a fresh non-null id; a voice
      // test publishes `turnId: null` and never reopens a reply.
      if (
        event.type === "speech.state" &&
        event.speaking &&
        turnId !== null &&
        turnId !== currentTurn.id &&
        // The core repeats the last turn that answered: a turn with no text is
        // not the one being said.
        currentTurn.text.trim() !== ""
      ) {
        kept = currentTurn;
        dismissed = null;
      }
    });
  });

  const still = $derived(stillMotion(store.state.settings?.reducedMotion));
  const turn = $derived(store.state.turn);
  const active = $derived(
    turn !== null &&
      !sameTurn(turn, dismissed) &&
      turn.permission === null &&
      (isRunning(turn) || sameTurn(turn, kept)),
  );
  const request = $derived.by(() => {
    if (turn === null) return null;
    const text = requestOf(turn.input);
    return text !== null && text.trim() !== "" ? text : null;
  });
  const files = $derived(turn === null ? [] : filesOf(turn.input));
  const asked = $derived(request !== null || files.length > 0);
  // Trimmed: the model's leading blank lines would fill the small box.
  const answer = $derived(turn === null ? "" : shownText(turn.text).trim());
  const hasAnswer = $derived(answer !== "");
  const ending = $derived(endingOf(turn));
  const shown = $derived(active && (asked || hasAnswer || ending !== null));

  let requestBox: HTMLElement | null | undefined = $state();
  let requestText: HTMLElement | null | undefined = $state();
  let requestScrollable = $state(false);

  function updateRequestScroll(): void {
    if (!requestBox) {
      requestScrollable = false;
      return;
    }
    requestScrollable = requestBox.scrollTop > 0 || !atBottom(requestBox);
  }

  $effect(() => {
    void [shown, request, files];
    untrack(() => {
      if (requestBox) requestBox.scrollTop = 0;
    });
    updateRequestScroll();
  });

  $effect(() => {
    if (!requestText || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => updateRequestScroll());
    observer.observe(requestText);
    return () => observer.disconnect();
  });

  let box: HTMLElement | null | undefined = $state();
  let answerText: HTMLElement | null | undefined = $state();
  const follow = new Follow();
  let answerScrollable = $state(false);

  $effect(() => {
    void [turn, shown];
    follow.reset();
    untrack(() => {
      if (box) box.scrollTop = 0;
    });
  });

  $effect(() => {
    if (!shown) {
      answerScrollable = false;
      return;
    }
    void [answer, ending];
    repin();
  });

  $effect(() => {
    if (!answerText || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => repin());
    observer.observe(answerText);
    return () => observer.disconnect();
  });

  function repin(): void {
    if (!box) {
      answerScrollable = false;
      return;
    }
    follow.pin(box, still);
    answerScrollable = box.scrollTop > 0 || !atBottom(box);
  }

  function onAnswerScroll(): void {
    if (!box) return;
    follow.scrolled(box);
    answerScrollable = box.scrollTop > 0 || !atBottom(box);
  }

  function close(): void {
    dismissed = turn;
    onclose?.();
  }
</script>

{#if shown}
  <article
    class="reply"
    class:failed={ending?.failed ?? false}
    class:still
    style:--request-lines={REQUEST_LINES}
    style:--answer-lines={ANSWER_LINES}
  >
    {#if asked}
      <!-- Focusable once it scrolls, so a long request scrolls with the keyboard too. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="request scroll"
        bind:this={requestBox}
        onscroll={updateRequestScroll}
        role="region"
        aria-label={texts.answer.request}
        tabindex={requestScrollable ? 0 : -1}
      >
        <div class="asked" bind:this={requestText}>
          {#if request !== null}<p lang={turn?.lang}>{texts.quoted(request)}</p>{/if}{#if files.length > 0}<FileChips paths={files} />{/if}
        </div>
      </div>
    {/if}
    {#if hasAnswer}
      <!-- Focusable once it scrolls, so a long answer scrolls with the keyboard too. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="answer scroll"
        bind:this={box}
        onscroll={onAnswerScroll}
        role="region"
        aria-label={texts.answer.region}
        tabindex={answerScrollable ? 0 : -1}
      >
        <p lang={turn?.lang} bind:this={answerText}>{answer}</p>
      </div>
    {/if}
    <div class="footer">
      <p class="ending" class:failed={ending?.failed ?? false} role="status">{ending?.text ?? ""}</p>
      <Button size="compact" onclick={close}>{texts.popups.close}</Button>
    </div>
  </article>
{/if}

<style>
  .reply {
    box-sizing: border-box;
    width: 340px;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: var(--space-12) var(--space-16);
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid var(--color-line-soft);
    border-left: var(--stroke-mark) solid var(--color-accent);
    box-shadow: var(--shadow-card);
    animation: up var(--duration-enter) var(--ease-out) both;
  }

  .reply.failed {
    border-color: var(--color-danger-line);
    border-left-color: var(--color-danger);
  }

  .reply.still {
    animation: none;
  }

  .scroll {
    max-height: calc(var(--lines) * var(--line));
    overflow-y: auto;
  }

  /* Keep the text as tall as its lines: Saira's glyph boxes exceed its
     leading by a few pixels, which would otherwise trigger a scroll bar even
     when every line fits. */
  .scroll > * {
    margin: 0;
    overflow: clip;
    overflow-wrap: anywhere;
  }

  .request {
    --lines: var(--request-lines);
    --line: calc(var(--leading-list) * var(--text-small));
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .asked > p {
    margin: 0;
  }

  .answer {
    --lines: var(--answer-lines);
    --line: calc(var(--leading-body) * var(--text-small));
    font-size: var(--text-small);
    line-height: var(--leading-body);
    color: var(--color-text);
  }

  .answer > p {
    white-space: pre-line;
  }

  .footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
  }

  .ending {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .ending.failed {
    color: var(--color-danger);
  }

  @keyframes up {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .reply {
      animation: none;
    }
  }
</style>
