<script lang="ts">
  // The reduced window's reply box, above the orb: shows the request (omitted
  // for Jarvis's own notices) and the names of its files, the received answer
  // as plain text without voice pacing (`shownText`, never `{@html}`), its
  // receipts, any interrupted or failed ending in a `role="status"` region,
  // and « Fermer ». A long answer is cut; « Lire en entier » shows it whole,
  // scrolling in place when the screen is too low.
  //
  // Shown only for a turn running or seen while the reduced window is visible
  // (`store.listen` catches short turns that start and finish in one batch,
  // before any `$effect` runs), or still spoken aloud when the window appears.
  // Hidden while an approval card is open, reopened by speech under an id other
  // than the turn's, and forgotten when the window hides. Never takes focus.
  import { tick, untrack } from "svelte";
  import { endingOf } from "../fullscreen/answer/ending";
  import { atBottom } from "../fullscreen/answer/follow";
  import { filesOf, requestOf } from "../fullscreen/answer/request";
  import { ANSWER_LINES, REQUEST_LINES } from "../fullscreen/answer/size";
  import { briefReceipts, receiptLines, receiptsOf } from "../receipts";
  import { shownText } from "../stores/answer";
  import { isRunning, type TurnView } from "../stores/hud";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import FileChips from "../ui/FileChips.svelte";
  import Message from "../ui/Message.svelte";
  import ReceiptLine from "../ui/ReceiptLine.svelte";

  /** The characters of a long answer shown before « Lire en entier » (`numbers.md`). */
  const CUT_CHARS = 260;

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

  /** The turn the user asked to read whole. */
  let wholeOf: TurnView | null = $state(null);

  function sameTurn(a: TurnView | null, b: TurnView | null): boolean {
    if (a === null || b === null) return false;
    return a === b || (a.id !== null && a.id === b.id);
  }

  $effect(() => {
    if (!visible) {
      wholeOf = null;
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
      // Speech under a non-null id other than the turn's reopens it; a voice
      // test publishes `turnId: null` and never does.
      if (
        event.type === "speech.state" &&
        event.speaking &&
        turnId !== null &&
        turnId !== currentTurn.id &&
        // A turn with no text has no answer to show again.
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
  const receipts = $derived(receiptsOf(turn));
  const shown = $derived(active && (asked || hasAnswer || ending !== null || receipts.length > 0));

  // By code point, so the cut never splits a character.
  const letters = $derived(Array.from(answer));
  const long = $derived(letters.length > CUT_CHARS || receipts.length > receiptLines(ANSWER_LINES));
  const whole = $derived(sameTurn(turn, wholeOf));
  const text = $derived(
    whole || letters.length <= CUT_CHARS ? answer : `${letters.slice(0, CUT_CHARS).join("").trimEnd()}…`,
  );
  const brief = $derived(
    whole ? { shown: receipts, others: 0, othersNotDone: 0 } : briefReceipts(receipts, receiptLines(ANSWER_LINES)),
  );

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
  let bodyScrollable = $state(false);

  function updateBodyScroll(): void {
    bodyScrollable = !!box && (box.scrollTop > 0 || !atBottom(box));
  }

  $effect(() => {
    void turn;
    untrack(() => {
      if (box) box.scrollTop = 0;
    });
  });

  $effect(() => {
    void [shown, text, brief];
    updateBodyScroll();
  });

  // The screen's height bounds the box, whatever its words.
  $effect(() => {
    if (!box || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => updateBodyScroll());
    observer.observe(box);
    return () => observer.disconnect();
  });

  /** Shows the answer and receipts whole; the button leaves, so they take the focus. */
  async function readAll(): Promise<void> {
    wholeOf = turn;
    await tick();
    box?.focus();
  }

  function close(): void {
    dismissed = turn;
    onclose?.();
  }
</script>

{#if shown}
  <Card
    element="article"
    class="reply"
    failed={ending?.failed ?? false}
    enter={!still}
    style="--request-lines: {REQUEST_LINES}"
  >
    {#if asked}
      <!-- Focusable once it scrolls, so a long request scrolls with the keyboard too. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (the box scrolls: the keyboard must reach it) -->
      <div
        class="request scroll text-body leading-list"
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
    {#if hasAnswer || receipts.length > 0}
      <!-- The one part that scrolls on a low screen; focusable once it does, for the keyboard. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (the box scrolls: the keyboard must reach it) -->
      <div
        class="body"
        bind:this={box}
        onscroll={updateBodyScroll}
        role="region"
        aria-label={texts.answer.region}
        tabindex={bodyScrollable ? 0 : -1}
      >
        {#if hasAnswer}
          <div class="answer text-body"><p lang={turn?.lang}>{text}</p></div>
        {/if}
        {#if receipts.length > 0}
          <ul class="receipts text-caption" aria-label={texts.answer.receipts}>
            {#each brief.shown as receipt (receipt.id)}
              <li><ReceiptLine text={receipt.text} lang={turn?.lang} outcome={receipt.outcome} /></li>
            {/each}
            {#if brief.others > 0}
              <li>{texts.answer.otherReceipts(brief.others, brief.othersNotDone, brief.shown.length === 0)}</li>
            {/if}
          </ul>
        {/if}
      </div>
    {/if}
    <div class="footer">
      <Message tone={ending?.failed ? "error" : "neutral"} class="ending" role="status">{ending?.text ?? ""}</Message>
      {#if long && !whole}
        <Button variant="quiet" class="read-all" onclick={() => void readAll()}>{texts.answer.readAll}</Button>
      {/if}
      <Button variant="quiet" class="close" onclick={close}>{texts.popups.close}</Button>
    </div>
  </Card>
{/if}

<style>
  /* The card's frame; its size and its column are the bubble's. */
  :global(.reply) {
    width: var(--width-notice);
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .request {
    --lines: var(--request-lines);
    --line: calc(var(--leading-list) * var(--text-body));
    flex: none;
    max-height: calc(var(--lines) * var(--line));
    overflow-y: auto;
    color: var(--color-text-muted);
  }

  /* Keep the text as tall as its lines: Saira's glyph boxes exceed its
     leading by a few pixels, which would otherwise trigger a scroll bar even
     when every line fits. */
  .request > *,
  .answer > *,
  .receipts li {
    margin: 0;
    overflow: clip;
    overflow-wrap: anywhere;
  }

  .asked > p {
    margin: 0;
  }

  /* The one part that gives way on a low screen. */
  .body {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    overflow-y: auto;
  }

  .body > * {
    flex: none;
  }

  .answer {
    color: var(--color-text);
  }

  .answer > p {
    white-space: pre-line;
  }

  .receipts {
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--color-text-muted);
  }

  .footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4) var(--space-12);
  }

  /* Mounted before it says anything; empty, it takes no room. */
  .footer > :global(.ending:empty) {
    position: absolute;
  }
</style>
