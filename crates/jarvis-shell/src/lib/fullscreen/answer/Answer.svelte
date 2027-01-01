<script lang="ts">
  // The bottom of the full screen (mockup `01-plein-ecran.png`):
  // the request between quotes, then the answer written word by word, each
  // word fading in (at the pace of the voice when it reads the answer,
  // `reveal.ts`), a caret after it while the turn runs or until the first
  // word shows, and how it ended when it was stopped or failed. Each has its
  // own box with a height of whole lines (`size.ts`), so a long request never runs into the answer
  // and a long answer never falls under the footer: the request
  // shows its first lines and scrolls; a long answer is written smaller, on as
  // many lines as the room under the core holds, and scrolls in place,
  // following the last word unless the user scrolled up (`follow.ts`). The model's text is shown as plain text, its Markdown
  // marks hidden (`shownWord`): never `{@html}`. Once it has text or a receipt, the
  // answer lights up under the pointer; a click, or Enter while it has the
  // focus, opens it whole in a large window (`AnswerPanel`), which follows
  // the text as it goes on: all of it received, ahead of the voice too. Once
  // the turn is over, a long answer and one with pages read say so by a link.
  // Under the words, a receipt per action done, failed or refused, as soon as
  // the core sends it (ADR-0239): last in the box, so they stay in view.
  import { untrack } from "svelte";
  import type { Clock } from "../../clock";
  import { language } from "../../language.svelte";
  import { shownWord } from "../../stores/answer";
  import { isRunning, type TurnView } from "../../stores/hud";
  import { briefReceipts, receiptLines, receiptsOf } from "../../receipts";
  import { stillMotion } from "../../still";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import FileChips from "../../ui/FileChips.svelte";
  import ReceiptLine from "../../ui/ReceiptLine.svelte";
  import { sourcesOf } from "../panels/sources";
  import AnswerPanel from "./AnswerPanel.svelte";
  import { Follow, atBottom } from "./follow";
  import { FrameTime } from "./frames.svelte";
  import Message from "../../ui/Message.svelte";
  import { Reveal, WORD_FADE_MS, WORD_STEP_MS, opacityAt, shownCount } from "./reveal";
  import { filesOf, requestOf } from "./request";
  import { ANSWER_LINES, REQUEST_LINES, answerSize, longLines } from "./size";

  let {
    turn,
    clock,
    partial = "",
    reducedMotion = false,
    lines = ANSWER_LINES,
    perLine = undefined,
    under = undefined,
    unit = 1,
  }: {
    turn: TurnView | null;
    clock: Clock;
    /** The request being spoken, as `listen.partial` gives it; empty when none. */
    partial?: string;
    /** The core's `reducedMotion` setting; the system's preference also counts (ENF-07). */
    reducedMotion?: boolean;
    /** The answer's lines at its full size before it scrolls (`size.ts`). */
    lines?: number;
    /** The characters one of those lines holds (`size.ts`'s `lineChars`). */
    perLine?: number;
    /** The height under the core in px, which a long answer may fill. */
    under?: number;
    /** The HUD's unit in px, which sizes that answer's lines. */
    unit?: number;
  } = $props();

  // The clock of a window does not change: read once.
  const frame = new FrameTime(untrack(() => clock));
  const still = $derived(stillMotion(reducedMotion));

  // A new schedule for each turn: the store makes a new object per turn.
  // With less motion, each word is shown once it may be: no pace, no fade.
  const reveal = $derived.by(() => {
    void turn;
    return new Reveal(still ? 0 : WORD_STEP_MS);
  });
  const words = $derived(turn?.answer.words ?? []);
  // `Reveal` extends one array in place: a new object per change tells the
  // readers it changed, with no copy of the array.
  const schedule = $derived({ times: turn === null ? [] : reveal.times(turn.answer) });
  const count = $derived(still ? schedule.times.length : shownCount(schedule.times, frame.now));
  // Words before this one have faded in: they are drawn once and left alone.
  const settled = $derived(still ? count : shownCount(schedule.times, frame.now - WORD_FADE_MS));
  const lastAt = $derived(still ? null : (schedule.times.at(-1) ?? null));
  const receipts = $derived(receiptsOf(turn));
  const room = $derived(receiptLines(lines));
  const brief = $derived(briefReceipts(receipts, room));
  // Together they keep to the room: a receipt alone has all of it.
  const receiptClamp = $derived(receipts.length > 1 ? 1 : room);
  const ending = $derived(endingOf(turn));
  // How the turn ended takes a line of its own, as a receipt does.
  const extraLines = $derived(Math.min(receipts.length, room) + (ending === null ? 0 : 1));
  const size = $derived(answerSize(words, lines, extraLines, perLine));
  const running = $derived(isRunning(turn));
  // Frames only while a word is due or fading: the caret blinks in CSS, so
  // a turn waiting on a card asks for no frame (ENF-02).
  const moving = $derived(lastAt !== null && frame.now < lastAt + WORD_FADE_MS);
  const request = $derived(turn === null ? null : requestOf(turn.input));
  const files = $derived(turn === null ? [] : filesOf(turn.input));
  const requesting = $derived(request !== null || files.length > 0 || partial !== "");
  // A finished answer gives way to the request being spoken; a running one stays.
  const answerShown = $derived(turn !== null && (running || partial === ""));

  $effect(() => {
    if (moving) return frame.run();
  });

  // Svelte sets it to `null` when the answer leaves the page.
  let box: HTMLElement | null | undefined = $state();
  const follow = new Follow();
  let following = $state(true);
  let scrolled = $state(false);

  $effect(() => {
    void turn;
    follow.reset();
    following = true;
  });

  // The last word, a new line, the caret, the ending or a receipt can each push the
  // text down: the last line comes to the bottom, smoothly unless the user
  // asks for less motion.
  $effect(() => {
    void [count, running, ending, receipts.length];
    repin();
  });

  // The text also changes height with no word added: its font loading, its
  // change of size easing, a window resized. The browser says when.
  let text: HTMLElement | undefined = $state();
  $effect(() => {
    if (text === undefined || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => repin());
    observer.observe(text);
    // The box gets shorter when what shows over the entry takes its room.
    if (box) observer.observe(box);
    return () => observer.disconnect();
  });

  function repin(): void {
    if (!box) return;
    follow.pin(box, still);
    following = follow.following;
  }

  function onscroll(): void {
    if (!box) return;
    follow.scrolled(box);
    following = follow.following;
    scrolled = box.scrollTop > 0;
  }

  // What the request takes of the room, its files included: a whole px more
  // would cost a long answer its last line.
  let requestSize: readonly ResizeObserverSize[] | undefined = $state();
  const requestHeight = $derived(requestSize?.[0]?.blockSize ?? 0);
  const bound = $derived(under === undefined ? null : longLines(under, requesting ? requestHeight : 0, unit));

  // The request: its first lines, then a fade where more is below.
  let requestBox: HTMLElement | null | undefined = $state();
  let requestScrolled = $state(false);
  let requestBelow = $state(false);

  $effect(() => {
    void request;
    void partial;
    onrequestscroll();
  });

  function onrequestscroll(): void {
    if (!requestBox) return;
    requestScrolled = requestBox.scrollTop > 0;
    requestBelow = !atBottom(requestBox);
  }

  // The whole answer, large, alone or beside its sources.
  let whole: "answer" | "sources" | null = $state(null);
  // Closed with its turn: left open, it would come back over the next one's
  // answer and take the focus. By id: a reload makes a new object for the
  // same turn (`stores/snapshot.ts`), still being read.
  const turnId = $derived(turn?.id ?? null);
  $effect(() => {
    void turnId;
    whole = null;
  });
  const hintId = $props.id();
  const written = $derived(turn !== null && turn.text.trim() !== "");
  // A receipt cut or only counted is read whole there, before any word too.
  const openable = $derived(written || receipts.length > 0);
  const sources = $derived(sourcesOf(turn));
  const readAll = $derived(!running && written && size === "compact");
  const seeSources = $derived(!running && written && sources.length > 0);

  function openWhole(): void {
    // A click that ends a selection of words leaves them selected.
    if (!openable || window.getSelection()?.isCollapsed === false) return;
    whole = "answer";
  }

  function openFrom(link: EventTarget | null, view: "answer" | "sources"): void {
    // WebKit does not focus a clicked button: the window gives the focus back to it.
    if (link instanceof HTMLElement) link.focus({ preventScroll: true });
    whole = view;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || event.repeat || !openable) return;
    event.preventDefault();
    whole = "answer";
  }

  function endingOf(shown: TurnView | null): { text: string; failed: boolean } | null {
    if (shown?.status === "interrupted") return { text: texts.answer.interrupted, failed: false };
    if (shown?.status === "failed") return { text: texts.answer.failed, failed: true };
    return null;
  }
</script>

{#snippet word(i: number, opacity?: number)}{#if words[i].line && i > 0}<br />{#if words[i].gap}<br />{/if}{/if}<span
    class="word"
    style:opacity>{shownWord(words[i].text)}</span
  >{" "}{/snippet}

{#if turn !== null || partial !== ""}
  <div
    class="conversation"
    style:--request-lines={REQUEST_LINES}
    style:--answer-lines={lines}
    style:--long-lines={bound}
  >
    {#if requesting}
      <div class="frame request-frame" bind:borderBoxSize={requestSize}>
        <!-- Focusable once it scrolls, so a long request scrolls with the keyboard too. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (the box scrolls: the keyboard must reach it) -->
        <div
          class="request scroll text-section weight-regular leading-body"
          class:live={partial !== ""}
          class:scrolled={requestScrolled}
          class:below={requestBelow}
          bind:this={requestBox}
          onscroll={onrequestscroll}
          role="region"
          aria-label={texts.answer.request}
          tabindex={requestBelow || requestScrolled ? 0 : -1}
        >
          {#if partial !== ""}
            <p class="partial">{texts.quoted(`${partial}…`)}</p>
          {:else if request !== null}
              <p lang={turn?.lang}>{texts.quoted(request)}</p>
            {/if}{#if partial === "" && files.length > 0}<FileChips paths={files} />{/if}
        </div>
      </div>
    {/if}
    {#if answerShown && (openable || running || ending !== null)}
      <div class="frame answer-frame" class:compact={size === "compact"}>
        <!-- Focusable so a long answer scrolls with the keyboard too, and opens
             large with Enter: a region keeps its words read, which a button's
             role would hide behind its label. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (the box scrolls: the keyboard must reach it) -->
        <div
          class="answer scroll"
          class:scrolled
          class:below={!following}
          class:compact={size === "compact"}
          class:bounded={size === "compact" && bound !== null}
          class:openable
          bind:this={box}
          {onscroll}
          onclick={openWhole}
          {onkeydown}
          role="region"
          aria-label={texts.answer.region}
          aria-describedby={openable ? hintId : undefined}
          tabindex={openable ? 0 : -1}
        >
          <p
            class={["text-answer", size === "compact" ? "text-body" : "text-subtitle"]}
            lang={turn?.lang}
            bind:this={text}
          >
            {#each { length: settled }, i}{@render word(i)}{/each}{#each { length: count - settled }, j}{@render word(
                settled + j,
                opacityAt(schedule.times[settled + j] ?? 0, frame.now),
              )}{/each}{#if running || (written && count === 0 && ending === null)}<span class="caret" aria-hidden="true">▍</span>{/if}<Message
                as="span"
                tone={ending?.failed ? "error" : "neutral"}
                class="ending"
                lang={language()}
                role="status">{ending?.text ?? ""}</Message
              >
          </p>
          <!-- Mounted before its first line, so a screen reader hears it. -->
          <ul class="receipts text-caption" style:--receipt-lines={receiptClamp} aria-label={texts.answer.receipts} aria-live="polite">
            {#each brief.shown as receipt (receipt.id)}
              <li><ReceiptLine text={receipt.text} lang={turn?.lang} outcome={receipt.outcome} /></li>
            {/each}
            {#if brief.others > 0}
              <li class="others">{texts.answer.otherReceipts(brief.others, brief.othersNotDone, brief.shown.length === 0)}</li>
            {/if}
          </ul>
        </div>
      </div>
    {/if}
    {#if answerShown && (readAll || seeSources)}
      <div class="links">
        {#if readAll}
          <Button variant="quiet" onclick={(e) => openFrom(e.currentTarget, "answer")} class="read-all">{texts.answer.readAll}</Button>
        {/if}
        {#if seeSources}
          <Button variant="quiet" onclick={(e) => openFrom(e.currentTarget, "sources")} class="see-sources">{texts.answer.seeSources}</Button>
        {/if}
      </div>
    {/if}
  </div>
  {#if openable && answerShown}
    <span class="visually-hidden" id={hintId}>{texts.answer.open}</span>
  {/if}
  {#if whole !== null && openable && answerShown}
    <AnswerPanel view={whole} {request} text={turn?.text ?? ""} lang={turn?.lang} {receipts} {sources} onclose={() => (whole = null)} />
  {/if}
{/if}

<style>
  .conversation {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-8);
    width: 100%;
    text-align: center;
  }

  p {
    margin: 0;
  }

  /* Each box sits in a frame that draws its keyboard focus: the box's fade
     is a mask, which would cut its own outline away. */
  .frame {
    /* Never squeezed by the other box: each keeps its own height. */
    flex-shrink: 0;
  }

  .frame:has(> .scroll:focus-visible) {
    outline: var(--focus-ring);
    outline-offset: var(--space-4);
  }

  .request-frame,
  .answer-frame {
    max-width: 100%;
  }

  /* A long answer keeps the reading width; `size.ts` counts its lines on it. */
  .answer-frame.compact {
    max-width: var(--width-prose);
  }

  /* The request and the answer each scroll in a box of whole lines, the
     heights `geometry.ts` keeps room for under the core. No scroll bar: a short fade at the edge
     says there is more, and the wheel and the keyboard still scroll. */
  .scroll {
    max-height: calc(var(--lines) * var(--line));
    /* The fade at an edge with more text past it: a third of a line, so
       the lines in the box stay readable. */
    --fade-top: calc(var(--line) / 3);
    --fade-bottom: calc(var(--line) / 3);
    overflow-y: auto;
    scrollbar-width: none;
    /* Words above the top, or below the bottom, are cut by a fade, not a
       hard edge: with no scroll bar, it says there is more. */
    --top: var(--color-mask);
    --bottom: var(--color-mask);
    mask-image: linear-gradient(
      to bottom,
      var(--top),
      var(--color-mask) var(--fade-top),
      var(--color-mask) calc(100% - var(--fade-bottom)),
      var(--bottom)
    );
  }

  /* The text is as tall as its lines. Saira's glyph boxes are taller than
     its leading (33 px for a line of 28 px at 21 px), and each word's span
     would add the difference under the last line: the box would scroll
     that far with every line in view, take the fade of a hidden line, and
     draw its first line faded and raised. The glyphs' ink stays inside the
     lines, so nothing visible is cut. */
  .scroll > p {
    overflow: clip;
  }

  /* WebKitGTK and older WebView2 read only the prefixed rule. */
  .scroll::-webkit-scrollbar {
    display: none;
  }

  .scroll.scrolled {
    --top: transparent;
  }

  .scroll.below {
    --bottom: transparent;
  }

  .scroll:focus-visible {
    outline: none;
  }

  .request {
    --lines: var(--request-lines);
    --line: calc(var(--leading-body) * var(--text-heading));
    letter-spacing: normal;
    /* Half its last line, so a request cut there reads as going on. */
    --fade-bottom: calc(var(--line) / 2);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  .request.live {
    color: var(--color-text-soft);
  }

  .answer {
    --line: calc(var(--leading-list) * var(--text-subtitle));
    /* At the full size's height, whatever the size; written smaller, more
       lines show in the same box. */
    --lines: var(--answer-lines);
    max-height: calc(var(--lines) * var(--leading-list) * var(--text-subtitle));
    /* A whole line: the words that went up fade out, and a smaller line
       cut at the box's top never shows half its letters sharp. */
    --fade-top: var(--line);
  }

  /* An answer that opens large: under the pointer, a faint glow of the
     accent behind the words and on them. */
  .answer.openable {
    cursor: pointer;
    transition:
      background-color var(--duration-switch) var(--ease-fade),
      text-shadow var(--duration-switch) var(--ease-fade);
  }

  .answer.openable:hover {
    background-color: var(--color-accent-fill);
    text-shadow: 0 0 var(--space-12) var(--color-line-strong);
  }

  /* A long answer: the body's size, read from the left. */
  .answer.compact {
    --line: calc(var(--leading-body) * var(--text-body));
    text-align: left;
  }

  /* The whole lines left under the request (`size.ts`'s `longLines`). */
  .answer.compact.bounded {
    max-height: calc(var(--long-lines) * var(--line));
  }

  /* How it ended, on its own line under the words. */
  .text-answer > :global(.ending:not(:empty)) {
    display: block;
    text-align: center;
  }

  .text-answer {
    /* The one change of size, past the box's lines, eases rather than jumps. */
    transition: font-size var(--duration-word) var(--ease-fade);
    text-wrap: pretty;
    overflow-wrap: anywhere;
  }

  .receipts {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-4) var(--space-12);
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--color-text-muted);
  }

  .receipts:has(> li) {
    margin-top: var(--space-8);
  }

  /* A long one (a mail to many people) never pushes the answer out: whole in
     the large panel and in the history. */
  .receipts li {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: var(--receipt-lines);
    line-clamp: var(--receipt-lines);
    overflow: hidden;
  }

  .links {
    display: flex;
    justify-content: center;
    gap: var(--space-16);
  }

  /* The mockup's caret: shown, then hidden, each half of 1 s. Stopped with
     less motion and in a hidden window (`base.css`). */
  .caret {
    color: var(--color-accent);
    animation: caret var(--duration-caret) steps(1) infinite;
  }

  @keyframes caret {
    50% {
      opacity: 0;
    }
  }
</style>
