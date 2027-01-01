<script lang="ts">
  // The full screen's header: the corner actions in the top left corner, and
  // in the top right one the clock, the date, the model's state while it is not
  // ready and the lines of the functions, all flush right. No brand nor tagline
  // on screen: the brand stays as the hidden heading a screen reader lands on.
  // The minimal view keeps the model's state and drops the clock and the lines.
  import type { Clock } from "../../clock";
  import { focusOnMount } from "../../nav/focus";
  import type { HomeEntry } from "../../protocol/HomeEntry";
  import type { Lang } from "../../protocol/Lang";
  import type { ModelHealth } from "../../protocol/ModelHealth";
  import type { PluginId } from "../../protocol/PluginId";
  import { texts } from "../../texts";
  import { formatClock, untilNextMinute } from "./clock";
  import { nextLineExpiry } from "./home";
  import type { KeyHint } from "../keys";
  import CornerActions from "./CornerActions.svelte";
  import HomeLines from "./HomeLines.svelte";
  import { modelLine } from "./model";

  let {
    lang,
    model,
    wallClock,
    onsettings,
    onhistory,
    onreduce,
    onminimal,
    minimal = false,
    problem = null,
    hints = [],
    updateReady = false,
    lines = [],
    hidden = [],
    credits = {},
    onopenline,
    infoWidth,
    infoInset = 0,
    cornerHeight = $bindable(0),
    startHeight = $bindable(0),
  }: {
    /** Jarvis's language, for the date. */
    lang: Lang;
    /** The model server's state; `null` before the core said one. */
    model: ModelHealth | null;
    /** The machine's time, for the clock (the demo stops it). */
    wallClock: Clock;
    /** Opens the settings from the header's corner. */
    onsettings: () => void;
    /** Opens the history from the header's corner. */
    onhistory: () => void;
    /** Reduces Jarvis to the orb, from the corner's help. */
    onreduce: () => void;
    /** Switches the minimal view. */
    onminimal?: () => void;
    /** Whether the minimal view is on. */
    minimal?: boolean;
    /** Why the last switch of the view was not taken. */
    problem?: string | null;
    /** The keys that work, listed by the corner's help. */
    hints?: readonly KeyHint[];
    /** Whether a downloaded update waits: the gear carries its mark. */
    updateReady?: boolean;
    /** The lines under the clock, in the order of the settings. */
    lines?: readonly HomeEntry[];
    /** The sources whose line is hidden by the settings. */
    hidden?: readonly PluginId[];
    /** The credit links the manifests declare, by source. */
    credits?: Readonly<Record<PluginId, string>>;
    /** Opens the window of the source a line names. */
    onopenline?: (source: PluginId, anchor: HTMLElement) => void;
    /** The widest the right column may be, so it stays clear of the core. */
    infoWidth?: number;
    /** The right column's inset from the margin, past a bar of functions on that side. */
    infoInset?: number;
    /** The top right corner's height, under which the right column starts. */
    cornerHeight?: number;
    /** The top left corner's height, under which the left column starts. */
    startHeight?: number;
  } = $props();

  let now = $state(0);

  // Read now, then once a minute, at the minute (the clock shows no
  // seconds), or when a shown line reaches its end.
  $effect.pre(() => {
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      now = wallClock.now();
      const expiry = nextLineExpiry(now, lines, hidden);
      const wait = expiry === null ? untilNextMinute(now) : Math.min(untilNextMinute(now), expiry - now);
      timer = setTimeout(tick, Math.max(1, wait));
    };
    tick();
    // A timer does not count a sleep, and a hidden page's runs late: read
    // the time again when the page comes back.
    const back = () => {
      clearTimeout(timer);
      tick();
    };
    document.addEventListener("visibilitychange", back);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", back);
    };
  });

  const clock = $derived(formatClock(now, lang));
  const line = $derived(modelLine(model));
</script>

<header>
  <div class="start" bind:offsetHeight={startHeight}>
    <h1 class="visually-hidden" tabindex="-1" use:focusOnMount>{texts.brand.name}</h1>
    <CornerActions {onsettings} {onhistory} {onreduce} {onminimal} {minimal} {hints} {updateReady} />
  </div>
  <div class="end text-caption" style:max-width={infoWidth === undefined ? null : `${infoWidth}px`} style:margin-right={infoInset === 0 ? null : `${infoInset}px`} bind:offsetHeight={cornerHeight}>
    {#if !minimal}
      <time class="clock" datetime={clock.datetime}>
        <span class="time num text-title weight-light leading-cap">{clock.time}</span>
        <span class="date">{clock.date}</span>
      </time>
    {/if}
    {#if problem !== null}<p class="model danger" role="alert">{problem}</p>{/if}
    <!-- Always there, so a screen reader announces a change of state; the
         share of a download is shown, not announced at each percent. -->
    <div role="status">
      {#if line !== null}
        <p class="model {line.tone}">
          <!-- One flex item, or the gap would part the words from their share. -->
          <span
            >{texts.modelState[line.state]}{#if line.percent !== null}<span class="num" aria-hidden="true"
                >&nbsp;{line.percent}&nbsp;%</span
              >{/if}</span
          >
        </p>
        {#if line.hint !== null}<p class="reason">{line.hint}</p>{/if}
      {/if}
    </div>
    {#if !minimal}
      <HomeLines {lines} {hidden} {now} {lang} {credits} onopen={onopenline} />
    {/if}
  </div>
</header>

<style>
  header {
    position: absolute;
    left: var(--edge-x);
    right: var(--edge-x);
    top: var(--edge-y);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    /* Its empty middle and foot leave the panels under it to the pointer. */
    pointer-events: none;
  }

  .start,
  .end {
    pointer-events: auto;
  }

  h1,
  p {
    margin: 0;
  }

  /* The targets reach past the margin, so the icons line up with it, like the
     clock. */
  .start {
    margin-top: calc(-1 * (var(--target-min) - var(--icon)) / 2);
    margin-left: calc(-1 * (var(--target-min) - var(--icon)) / 2);
  }

  .end {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    min-width: 0;
    color: var(--color-text-muted);
    text-align: right;
  }

  [role="status"] {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  .model {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: var(--space-8);
    margin-block: var(--space-4);
  }

  .working {
    color: var(--color-accent);
  }

  /* A beating mark, never the words: they keep their contrast (StatusBadge). */
  .working::before {
    content: "";
    flex: none;
    width: var(--size-mark);
    height: var(--size-mark);
    background: currentColor;
    animation: beat var(--duration-beat) var(--ease-pulse) infinite;
  }

  .muted {
    color: var(--color-text-muted);
  }

  .warning {
    color: var(--color-warning);
  }

  .danger {
    color: var(--color-danger);
  }

  @keyframes beat {
    50% {
      opacity: var(--opacity-beat);
    }
  }

  .clock {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  /* The mockup's room under digits set with no line spacing. */
  .time {
    margin-bottom: var(--space-12);
    color: var(--color-text);
    letter-spacing: normal;
  }
</style>
