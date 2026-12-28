<script lang="ts">
  // The popups a plugin showed (ADR-0067), read from the core's
  // `popup.shown` and `popup.closed`: the newest open one is drawn in its
  // place, and the one before it once its leave has ended. The frame's
  // motion and its content's are pure functions of the HUD's clock, drawn at
  // most 30 frames a second (§ 6.5) and not at all at rest or with reduced
  // motion (ENF-07). An open screen look is never at rest: its dashes march.
  import { onDestroy, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { systemClock, type Clock } from "../clock";
  import type { PopupView } from "../stores/hud";
  import { stillMotion } from "../still";
  import PopupCard from "./PopupCard.svelte";
  import { frameMotion } from "./motion";
  import { sinceChangesInMs } from "./file/change";
  import { contentSettledAtMs } from "./settle";

  interface Props {
    /** The popups the store keeps, oldest first. */
    popups: readonly PopupView[];
    /** The HUD's clock, in ms: the core's, which `popup.shown` is stamped with. */
    clock: Clock;
    /** The calendar's time, since the epoch: when a file was changed is told on it. */
    calendar?: Clock;
    send: Send;
    /** The core's `reducedMotion` setting; the system's preference also counts. */
    reducedMotion: boolean;
  }

  let { popups, clock, calendar = systemClock, send, reducedMotion }: Props = $props();

  /** At most 30 frames a second (§ 6.5); 1 ms early still counts as on time. */
  const FRAME_MS = 1000 / 30 - 1;

  const still = $derived(stillMotion(reducedMotion));
  // The clock is read once here, and again by the effect below at every change.
  let now = $state(untrack(() => clock.now()));

  const views = $derived(
    popups.map((view) => ({
      view,
      motion: frameMotion({ openedAtMs: view.shownAtMs, closedAtMs: view.closedAtMs }, now, still),
    })),
  );
  /** The newest popup still on screen: a closed one keeps its place while it leaves. */
  const shown = $derived(views.filter((entry) => entry.motion.present).at(-1) ?? null);
  /** The drawn popup's content still moves: rows or lines coming in, or the screen look's dashes. */
  const filling = $derived(!still && shown !== null && shown.view.closedAtMs === null && now < contentSettledAtMs(shown.view));
  const moving = $derived(filling || views.some((entry) => entry.motion.moving));
  /** The next popup due, when the clock is behind its `popup.shown`. */
  const nextOpeningMs = $derived(
    views.reduce(
      (next, entry) =>
        entry.view.closedAtMs === null && entry.view.shownAtMs > now
          ? Math.min(next, entry.view.shownAtMs)
          : next,
      Number.POSITIVE_INFINITY,
    ),
  );

  /** When the drawn popup's file was changed; `null` for any other popup. */
  const changedAtMs = $derived(shown?.view.surface.kind === "file_change" ? shown.view.surface.changedAtMs : null);
  /** Counts the waits ended below. */
  let minutes = $state(0);
  /** Read again at each frame drawn, and each time the file's age reaches a new minute. */
  const calendarMs = $derived.by(() => {
    void now;
    void minutes;
    return calendar.now();
  });

  // « il y a une minute » moves on with no frame to draw, reduced motion included.
  $effect(() => {
    if (changedAtMs === null) return;
    const next = setTimeout(() => (minutes += 1), sinceChangesInMs(changedAtMs, calendarMs));
    return () => clearTimeout(next);
  });

  let frameId: number | null = null;
  let wait: ReturnType<typeof setTimeout> | null = null;
  const asked = new Set<string>();

  /** Draws frames while something moves, waiting for the next popup if the clock is early. */
  function animate(): void {
    if (still || frameId !== null || wait !== null) return;
    if (nextOpeningMs !== Number.POSITIVE_INFINITY) {
      wait = setTimeout(
        () => {
          wait = null;
          now = clock.now();
          animate();
        },
        Math.max(0, nextOpeningMs - now),
      );
      return;
    }
    if (!moving) return;
    let last = -Infinity;
    const step = (time: number) => {
      frameId = null;
      if (time - last >= FRAME_MS) {
        last = time;
        now = clock.now();
      }
      if (moving) frameId = requestAnimationFrame(step);
    };
    frameId = requestAnimationFrame(step);
  }

  // A popup shown, closed or replaced, or the setting changed, draws one
  // frame at once and starts the loop again if something still moves.
  $effect(() => {
    for (const popup of popups) {
      void popup.shownAtMs;
      void popup.closedAtMs;
    }
    void still;
    now = clock.now();
    // `animate` reads `now` (through the next opening): untracked, so
    // setting the time here does not run the effect again.
    if (!still) untrack(animate);
  });

  /** Asks the core to close the popup; it leaves when `popup.closed` comes. */
  function close(id: string): void {
    if (asked.has(id)) return;
    asked.add(id);
    void send({ type: "popup.close", popupId: id }).then(
      (outcome) => {
        // The core refused it: a second press may ask again.
        if (outcome.status === "rejected") asked.delete(id);
      },
      () => asked.delete(id),
    );
  }

  onDestroy(() => {
    if (frameId !== null) cancelAnimationFrame(frameId);
    if (wait !== null) clearTimeout(wait);
  });
</script>

{#if shown !== null}
  <PopupCard view={shown.view} nowMs={now} {calendarMs} reducedMotion={still} {send} onclose={close} />
{/if}
