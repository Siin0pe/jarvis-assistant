<script lang="ts">
  // The full screen's header (JAR-145, mockup `Main`): the brand and a
  // tagline that stays true, the model's state while it is not ready, the
  // clock in Jarvis's language, and the two corner actions beside it
  // (JAR-194). The orb is reached by Escape and by the tray icon's « Mode
  // orbe », so the header has no « Réduire » button.
  import type { Clock } from "../../clock";
  import { focusOnMount } from "../../nav/focus";
  import type { Lang } from "../../protocol/Lang";
  import type { ModelHealth } from "../../protocol/ModelHealth";
  import { texts } from "../../texts";
  import { formatClock, untilNextMinute } from "./clock";
  import CornerActions from "./CornerActions.svelte";
  import { modelLine } from "./model";

  let {
    lang,
    model,
    reachingOut,
    wallClock,
    onsettings,
    onhistory,
  }: {
    /** Jarvis's language, for the date. */
    lang: Lang;
    /** The model server's state; `null` before the core said one. */
    model: ModelHealth | null;
    /** The plugins on that may reach the Internet, by name; `null` when unknown. */
    reachingOut: string[] | null;
    /** The machine's time, for the clock (the demo stops it). */
    wallClock: Clock;
    /** Opens the settings from the header's corner. */
    onsettings: () => void;
    /** Opens the history from the header's corner. */
    onhistory: () => void;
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
  const tagline = $derived(
    reachingOut === null
      ? texts.brand.taglineUnknown
      : reachingOut.length === 0
        ? texts.brand.tagline
        : texts.brand.taglineOnline(reachingOut),
  );
</script>

<header>
  <div>
    <h1 class="text-brand" tabindex="-1" use:focusOnMount>{texts.brand.name}</h1>
    <p class="tagline text-caption">{tagline}</p>
    <!-- Always there, so a screen reader announces a change of state; the
         share of a download is shown, not announced at each percent. -->
    <div role="status">
      {#if line !== null}
        <p class="model {line.tone}">
          {texts.modelState[line.state]}{#if line.percent !== null}<span class="num" aria-hidden="true"
              >&nbsp;{line.percent}&nbsp;%</span
            >{/if}
          {#if line.reason !== null}<span class="reason">{line.reason}</span>{/if}
        </p>
      {/if}
    </div>
  </div>
  <div class="end">
    <CornerActions {onsettings} {onhistory} />
    <time class="clock" datetime={clock.datetime}>
      <span class="time num">{clock.time}</span>
      <span class="date text-caption">{clock.date}</span>
    </time>
  </div>
</header>

<style>
  header {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    top: var(--space-36);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }

  h1,
  p {
    margin: 0;
  }

  .tagline {
    margin-top: var(--space-4);
  }

  .model {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-6);
    max-width: 420px;
    margin-top: var(--space-10);
    font-size: var(--text-caption);
    font-weight: var(--weight-medium);
  }

  .working {
    color: var(--color-accent);
  }

  /* A beating mark, never the words: they keep their contrast (StatusBadge). */
  .working::before {
    content: "";
    width: var(--space-6);
    height: var(--space-6);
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
      opacity: 0.35;
    }
  }

  .end {
    display: flex;
    align-items: center;
    gap: var(--space-28);
  }

  .clock {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  .time {
    font-size: var(--text-title);
    font-weight: var(--weight-light);
    line-height: 1;
  }

  .date {
    margin-top: var(--space-4);
  }
</style>
