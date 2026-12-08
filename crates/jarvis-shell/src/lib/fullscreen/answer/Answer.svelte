<script lang="ts">
  // The bottom of the full screen (JAR-143, mockup `01-plein-ecran.png`):
  // the request between quotes, then the answer written word by word, each
  // word fading in, a caret after it while the turn runs, and how it ended
  // when it was stopped or failed. A long answer is written smaller
  // (`size.ts`) and scrolls in place with no scroll bar, following the last
  // word unless the user scrolled up. The model's text is shown as plain
  // text, Markdown marks included: never `{@html}`.
  import { untrack } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import type { Clock } from "../../clock";
  import type { UserInput } from "../../protocol/UserInput";
  import { isRunning, type TurnView } from "../../stores/hud";
  import { texts } from "../../texts";
  import { FrameTime } from "./frames.svelte";
  import { Reveal, WORD_FADE_MS, opacityAt, shownCount } from "./reveal";
  import { answerSize } from "./size";

  let { turn, clock }: { turn: TurnView | null; clock: Clock } = $props();

  // The clock of a window does not change: read once.
  const frame = new FrameTime(untrack(() => clock));
  const still = $derived(prefersReducedMotion.current);

  // A new schedule for each turn: the store makes a new object per turn.
  const reveal = $derived.by(() => {
    void turn;
    return new Reveal();
  });
  const words = $derived(turn?.answer.words ?? []);
  // With less motion, each word is shown as it arrives: no pace, no fade.
  // `Reveal` extends one array in place: a new object per change tells the
  // readers it changed, with no copy of the array.
  const schedule = $derived(still ? null : { times: reveal.times(words) });
  const count = $derived(schedule === null ? words.length : shownCount(schedule.times, frame.now));
  // Words before this one have faded in: they are drawn once and left alone.
  const settled = $derived(schedule === null ? count : shownCount(schedule.times, frame.now - WORD_FADE_MS));
  const lastAt = $derived(schedule?.times.at(-1) ?? null);
  const size = $derived(answerSize(words));
  const running = $derived(isRunning(turn));
  // Frames only while a word is due or fading: the caret blinks in CSS, so
  // a turn waiting on a card asks for no frame (ENF-02).
  const moving = $derived(lastAt !== null && frame.now < lastAt + WORD_FADE_MS);
  const request = $derived(turn === null ? null : requestOf(turn.input));
  const ending = $derived(endingOf(turn));

  $effect(() => {
    if (moving) return frame.run();
  });

  let box: HTMLElement | undefined = $state();
  let following = $state(true);
  let scrolled = $state(false);

  $effect(() => {
    void turn;
    following = true;
  });

  // The last word, a new line, the caret or the ending can each push the
  // text down.
  $effect(() => {
    void [count, running, ending];
    if (box === undefined || !following) return;
    box.scrollTop = box.scrollHeight;
    onscroll();
  });

  function onscroll(): void {
    if (box === undefined) return;
    following = box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
    scrolled = box.scrollTop > 0;
  }

  /** What the user asked, as they said or typed it; a notice is Jarvis's own words. */
  function requestOf(input: UserInput): string | null {
    return input.source === "notice" ? null : input.text;
  }

  function endingOf(shown: TurnView | null): { text: string; failed: boolean } | null {
    if (shown?.status === "interrupted") return { text: texts.answer.interrupted, failed: false };
    if (shown?.status === "failed") return { text: shown.error ?? texts.answer.failed, failed: true };
    return null;
  }
</script>

{#snippet word(i: number, opacity?: number)}{#if words[i].line && i > 0}<br />{/if}<span
    class="word"
    style:opacity>{words[i].text}</span
  >{" "}{/snippet}

{#if turn !== null}
  <div class="conversation">
    {#if request !== null}
      <p class="request">« {request} »</p>
    {/if}
    {#if count > 0 || running || ending !== null}
      <!-- Focusable so a long answer scrolls with the keyboard too. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="answer"
        class:scrolled
        class:below={!following}
        class:compact={size === "compact"}
        bind:this={box}
        {onscroll}
        role="region"
        aria-label={texts.answer.region}
        tabindex={count > 0 ? 0 : -1}
      >
        <p class="text-answer">
          {#each { length: settled }, i}{@render word(i)}{/each}{#each { length: count - settled }, j}{@render word(
              settled + j,
              opacityAt(schedule?.times[settled + j] ?? 0, frame.now),
            )}{/each}{#if running}<span class="caret" aria-hidden="true">▍</span>{/if}{#if ending !== null}<span
              class="ending"
              class:failed={ending.failed}
              role="status">{ending.text}</span
            >{/if}
        </p>
      </div>
    {/if}
  </div>
{/if}

<style>
  .conversation {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-12);
    text-align: center;
  }

  p {
    margin: 0;
  }

  .request {
    font-size: var(--text-section);
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }

  /* Three whole lines of answer, then it scrolls (JAR-221): the mockup's
     two and a half lines cut the first and the last line in half. No scroll
     bar: a short fade at the edge says there is more, and the wheel and the
     keyboard still scroll. */
  .answer {
    --size: var(--text-answer);
    --line: calc(var(--leading-answer) * var(--size));
    /* `size.ts` counts what three lines of this width hold. */
    max-width: 820px;
    /* Three lines at the mockup's size, whatever the size: it never grows
       over the footer (`stage.ts`'s `CHIPS_FROM_BOTTOM`). */
    max-height: calc(3 * var(--leading-answer) * var(--text-answer));
    /* The fade at an edge with more text past it: a third of a line, so
       the lines in the box stay readable. */
    --fade: calc(var(--line) / 3);
    overflow-y: auto;
    scrollbar-width: none;
    /* Words above the top, or below the bottom, are cut by a fade, not a
       hard edge: with no scroll bar, it says there is more. */
    --top: black;
    --bottom: black;
    mask-image: linear-gradient(to bottom, var(--top), black var(--fade), black calc(100% - var(--fade)), var(--bottom));
  }

  /* WebKitGTK and older WebView2 read only the prefixed rule. */
  .answer::-webkit-scrollbar {
    display: none;
  }

  /* A long answer: smaller, so more of it fits in the same box. */
  .answer.compact {
    --size: var(--text-subtitle);
  }

  .answer:focus-visible {
    outline: var(--focus-ring);
    outline-offset: var(--space-4);
  }

  .answer.scrolled {
    --top: transparent;
  }

  .answer.below {
    --bottom: transparent;
  }

  .text-answer {
    font-size: var(--size);
    /* The one change of size, past three lines, eases rather than jumps. */
    transition: font-size var(--duration-word) var(--ease-fade);
    text-wrap: pretty;
    overflow-wrap: anywhere;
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

  /* After the last word, in the answer's line: no line of its own to take. */
  .ending {
    font-size: var(--text-body);
    color: var(--color-text-muted);
  }

  .ending.failed {
    color: var(--color-danger);
  }
</style>
