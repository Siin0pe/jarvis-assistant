<script lang="ts">
  // The bottom of the full screen (JAR-143, mockup `01-plein-ecran.png`):
  // the request between quotes, then the answer written word by word, each
  // word fading in, a caret after it while the turn runs, and how it
  // ended when it was stopped or failed. A long answer
  // scrolls inside its place and follows the last word, unless the user
  // scrolled up to read. The model's text is shown as plain text, Markdown
  // marks included: never `{@html}`.
  import { untrack } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import type { Clock } from "../../clock";
  import type { UserInput } from "../../protocol/UserInput";
  import type { TurnView } from "../../stores/hud";
  import { texts } from "../../texts";
  import { FrameTime } from "./frames.svelte";
  import { MOCKUP_PACE, Reveal, WORD_FADE_MS, caretShown, opacityAt, shownCount } from "./reveal";

  let { turn, clock }: { turn: TurnView | null; clock: Clock } = $props();

  // The clock of a window does not change: read once.
  const frame = new FrameTime(untrack(() => clock));
  const still = $derived(prefersReducedMotion.current);

  // A new schedule for each turn: the store makes a new object per turn.
  const reveal = $derived.by(() => {
    void turn;
    return new Reveal(MOCKUP_PACE);
  });
  const words = $derived(turn?.answer.words ?? []);
  // With less motion, each word is shown as it arrives: no pace, no fade.
  const times = $derived(still ? null : reveal.times(words));
  const count = $derived(times === null ? words.length : shownCount(times, frame.now));
  const lastAt = $derived(times?.at(-1) ?? null);
  const running = $derived(turn?.status === "running" || turn?.status === "waiting_permission");
  const moving = $derived(!still && (running || (lastAt !== null && frame.now < lastAt + WORD_FADE_MS)));
  const caret = $derived(
    running && turn !== null && caretShown(lastAt ?? turn.startedAtMs, frame.now, !still),
  );
  const request = $derived(turn === null ? null : requestOf(turn.input));
  const ending = $derived(endingOf(turn));

  $effect(() => {
    if (moving) return frame.run();
  });

  let box: HTMLElement | undefined = $state();
  let following = true;
  let scrolled = $state(false);

  $effect(() => {
    void turn;
    following = true;
  });

  $effect(() => {
    void count;
    if (box === undefined || !following) return;
    box.scrollTop = box.scrollHeight;
    scrolled = box.scrollTop > 0;
  });

  function onscroll(): void {
    if (box === undefined) return;
    following = box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
    scrolled = box.scrollTop > 0;
  }

  function opacity(i: number): number | undefined {
    if (times === null) return undefined;
    const value = opacityAt(times[i], frame.now, WORD_FADE_MS);
    return value < 1 ? value : undefined;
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
        bind:this={box}
        {onscroll}
        role="region"
        aria-label={texts.answer.region}
        tabindex={count > 0 ? 0 : -1}
      >
        <p class="text-answer">
          {#each words as word, i (i)}{#if i < count}{#if word.line && i > 0}<br />{/if}<span
                class="word"
                style:opacity={opacity(i)}>{word.text}</span
              >{" "}{/if}{/each}{#if running}<span class="caret" class:off={!caret} aria-hidden="true">▍</span>{/if}{#if ending !== null}<span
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

  /* The mockup's two lines of answer, then it scrolls: half a line more
     shows, faded, that words went up. */
  .answer {
    --line: calc(var(--leading-answer) * var(--text-answer));
    max-width: 820px;
    max-height: calc(2.5 * var(--line));
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--color-line) transparent;
  }

  .answer:focus-visible {
    outline: var(--focus-ring);
    outline-offset: var(--space-4);
  }

  /* Words above the top are cut by a fade, not a hard edge. */
  .answer.scrolled {
    mask-image: linear-gradient(to bottom, transparent, black var(--line));
  }

  .text-answer {
    text-wrap: pretty;
    overflow-wrap: anywhere;
  }

  .caret {
    color: var(--color-accent);
  }

  .caret.off {
    visibility: hidden;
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
