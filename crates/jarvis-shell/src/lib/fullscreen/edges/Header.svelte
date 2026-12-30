<script lang="ts">
  // The full screen's header: the clock (57 px) and date (20 px) in the top
  // left corner, and the corner actions in the top right one, with the
  // model's state under them, small, while it is not ready.
  // No brand nor tagline on screen: the
  // brand stays as the hidden heading a screen reader lands on. The orb is
  // reached by a corner action, by Escape and by the tray icon's « Passer en
  // mode orbe ». The minimal view keeps the model's state and drops the
  // clock, the weather and what comes next.
  import type { Clock } from "../../clock";
  import { focusOnMount } from "../../nav/focus";
  import type { Lang } from "../../protocol/Lang";
  import type { ModelHealth } from "../../protocol/ModelHealth";
  import type { UpcomingItem } from "../../protocol/UpcomingItem";
  import type { WeatherReading } from "../../protocol/WeatherReading";
  import { texts } from "../../texts";
  import { formatClock, untilNextMinute } from "./clock";
  import type { KeyHint } from "../keys";
  import CornerActions from "./CornerActions.svelte";
  import { modelLine } from "./model";
  import Upcoming from "./Upcoming.svelte";
  import Weather from "./Weather.svelte";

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
    upcoming = null,
    weather = null,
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
    /** Reduces Jarvis to the orb from the header's corner. */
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
    /** What comes next, under the date; `null` shows nothing. */
    upcoming?: UpcomingItem | null;
    /** The weather, under the date; `null` shows nothing. */
    weather?: WeatherReading | null;
  } = $props();

  let now = $state(0);

  // Read now, then once a minute, at the minute: the clock shows no seconds.
  $effect.pre(() => {
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      now = wallClock.now();
      timer = setTimeout(tick, untilNextMinute(now));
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
  <div class="start">
    <h1 class="visually-hidden" tabindex="-1" use:focusOnMount>{texts.brand.name}</h1>
    {#if !minimal}
      <time class="clock" datetime={clock.datetime}>
        <span class="time num">{clock.time}</span>
        <span class="date">{clock.date}</span>
      </time>
      <Weather reading={weather} {now} {lang} />
      <Upcoming next={upcoming} {now} {lang} />
    {/if}
  </div>
  <div class="end">
    <div class="actions">
      <CornerActions {onsettings} {onhistory} {onreduce} {onminimal} {minimal} {hints} {updateReady} />
    </div>
    {#if problem !== null}<p class="model danger" role="alert">{problem}</p>{/if}
    <!-- Always there, so a screen reader announces a change of state; the
         share of a download is shown, not announced at each percent. -->
    <div role="status">
      {#if line !== null}
        <p class="model {line.tone}">
          {texts.modelState[line.state]}{#if line.percent !== null}<span class="num" aria-hidden="true"
              >&nbsp;{line.percent}&nbsp;%</span
            >{/if}
          {#if line.hint !== null}<span class="reason">{line.hint}</span>{/if}
        </p>
      {/if}
    </div>
  </div>
</header>

<style>
  header {
    position: absolute;
    left: var(--space-48);
    right: var(--space-48);
    top: var(--space-32);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }

  h1,
  p {
    margin: 0;
  }

  .start {
    max-width: 320px;
  }

  /* The actions' 44 px targets reach past the header's right edge, so their
     20 px icons line up with the margin, 48 px in like the clock. */
  .actions {
    margin-right: calc(-1 * (var(--target-min) - 20px) / 2);
    margin-top: calc(-1 * (var(--target-min) - 20px) / 2);
  }

  .end {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  /* Under the corner actions, small and flush with the right margin. */
  .model {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: var(--space-4);
    max-width: 280px;
    margin-top: var(--space-4);
    font-size: var(--text-small);
    font-weight: var(--weight-regular);
    text-align: right;
  }

  .working {
    color: var(--color-accent);
  }

  /* A beating mark, never the words: they keep their contrast (StatusBadge). */
  .working::before {
    content: "";
    width: var(--space-8);
    height: var(--space-8);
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

  .reason {
    flex-basis: 100%;
    font-weight: var(--weight-regular);
    color: var(--color-text-muted);
  }

  @keyframes beat {
    50% {
      opacity: var(--opacity-beat);
    }
  }

  .clock {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }

  .time {
    font-size: var(--text-clock);
    font-weight: var(--weight-light);
    line-height: 1;
  }

  .date {
    margin-top: var(--space-4);
    font-size: var(--text-heading);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }
</style>
