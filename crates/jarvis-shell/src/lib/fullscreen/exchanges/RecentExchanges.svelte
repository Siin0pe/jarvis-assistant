<script lang="ts">
  // The open conversation's recent answered exchanges, on the right of the
  // full screen (JAR-571, ADR-0154): at most 5 exchanges excluding the turn
  // shown at the bottom, in discreet plain text (1 line for the request, 2
  // for the answer), fading after 1 minute without a turn or voice (0.25 s
  // `--duration-word`, instant with reduced motion) and recalled by hovering
  // or focusing the « Derniers échanges » handle. Yields to the confirmation
  // card, notices and Activity; hover or focus replaces only Activity. Below
  // 1,152 px, never shown alone and recalled on an opaque ground.
  import { onDestroy, untrack } from "svelte";
  import type { Clock } from "../../clock";
  import type { Exchange } from "../../protocol/Exchange";
  import type { TurnId } from "../../protocol/TurnId";
  import { shownText } from "../../stores/answer";
  import { visibleExchanges } from "../../stores/exchanges";
  import { texts } from "../../texts";
  import { LAYOUT } from "../links";
  import { exchangesVisibility, remainingIdleMs } from "./visibility";

  let {
    exchanges,
    currentTurnId,
    active,
    lastActivityAtMs,
    clock,
    reducedMotion = false,
    blocked = false,
    activityShown = false,
    narrow = false,
    column = { margin: LAYOUT.panelMargin, width: LAYOUT.panelWidth },
    topPx,
    maxHeightPx,
    hidden = false,
    onhistory,
    onrecall,
  }: {
    /** Answered exchanges of the open conversation, oldest first. */
    exchanges: readonly Exchange[];
    /** The turn currently shown at the bottom of the full screen (excluded). */
    currentTurnId: TurnId | null;
    /** `true` while a turn runs or Jarvis speaks: suspends the 1-minute fade. */
    active: boolean;
    /** `tsMs` of the last turn start, turn end, voice end or loaded exchanges. */
    lastActivityAtMs: number | null;
    /** The store's clock, for the single 1-minute fade timer. */
    clock: Clock;
    /** No fade animation (the system's preference or the core's setting, ENF-07). */
    reducedMotion?: boolean;
    /** A confirmation card or notice occupies the right column: hide completely. */
    blocked?: boolean;
    /** The Activity panel has rows: hide automatically, recall replaces it. */
    activityShown?: boolean;
    /** Window width below 1,152 px: hide automatically, recall on opaque ground. */
    narrow?: boolean;
    /** The side panels' margin and width, which the list takes. */
    column?: { margin: number; width: number };
    /** Screen y where the right-hand panel area starts, in px (`stage.ts`). */
    topPx: number;
    /** Maximum height of the panel area above the request, in px (`stage.ts`). */
    maxHeightPx: number | null;
    /** Hidden in the minimal view, its state kept. */
    hidden?: boolean;
    /** Opens the full history screen. */
    onhistory: () => void;
    /** Reports whether hover/focus is currently replacing the Activity panel. */
    onrecall?: (recalled: boolean) => void;
  } = $props();

  const panelId = $props.id();
  const shown = $derived(visibleExchanges(exchanges, currentTurnId));

  let hovered = $state(false);
  let focused = $state(false);
  const recalled = $derived(hovered || focused);

  let now = $state(untrack(() => clock.now()));

  // Single timer on the store's clock for the 1-minute fade: suspended while
  // a turn runs, Jarvis speaks, or the user hovers or focuses the zone.
  // `$effect.pre` refreshes `now` before the DOM updates so clearing a notice
  // or card after the minute never flashes an expired list for one frame.
  $effect.pre(() => {
    const current = clock.now();
    now = current;
    if (shown.length === 0 || blocked || active || recalled || lastActivityAtMs === null) return;
    const remaining = remainingIdleMs(lastActivityAtMs, current);
    if (remaining <= 0) return;
    let timer: ReturnType<typeof setTimeout>;
    let last = current;
    const arm = (delay: number) => {
      timer = setTimeout(() => {
        const at = clock.now();
        now = at;
        const left = remainingIdleMs(lastActivityAtMs, at);
        // Stop re-arming on a frozen demo clock (`at === last`).
        if (left > 0 && at !== last) {
          last = at;
          arm(left);
        }
      }, delay);
    };
    const refresh = () => {
      clearTimeout(timer);
      const at = clock.now();
      now = at;
      const left = remainingIdleMs(lastActivityAtMs, at);
      if (left > 0) {
        last = at;
        arm(left);
      }
    };
    arm(remaining);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  });

  const vis = $derived(
    exchangesVisibility({
      hasExchanges: shown.length > 0,
      blocked,
      activityShown,
      narrow,
      active,
      lastActivityAtMs,
      nowMs: now,
      recalled,
    }),
  );

  // Reset hover/focus when the zone disappears (card, notice, empty session)
  // so it never stays stuck recalled when it returns.
  $effect(() => {
    if (!vis.present) {
      hovered = false;
      focused = false;
    }
  });

  $effect(() => {
    onrecall?.(vis.replacesActivity);
  });

  onDestroy(() => onrecall?.(false));

  function onfocusout(event: FocusEvent): void {
    const to = event.relatedTarget;
    if (!(to instanceof Node && (event.currentTarget as Node).contains(to))) focused = false;
  }
</script>

{#if vis.present}
  <aside
    class="exchanges"
    class:still={reducedMotion}
    {hidden}
    aria-label={texts.exchanges.title}
    style:--exchanges-top="{topPx}px"
    style:--exchanges-max-height={maxHeightPx === null ? null : `${maxHeightPx}px`}
    style:--exchanges-margin="{column.margin}px"
    style:--exchanges-width="{column.width}px"
    onmouseenter={() => (hovered = true)}
    onmouseleave={() => (hovered = false)}
    onfocusin={() => (focused = true)}
    {onfocusout}
  >
    <button
      type="button"
      class="handle text-label"
      aria-expanded={vis.list}
      aria-controls={panelId}
      onclick={(event) => event.currentTarget.focus()}
    >
      {texts.exchanges.title}
    </button>

    <div
      id={panelId}
      class="panel"
      class:faded={!vis.list}
      class:opaque={vis.opaque}
      class:still={reducedMotion}
      aria-hidden={!vis.list}
    >
      <ol class="list">
        {#each shown as exchange (exchange.turnId)}
          <li class="item">
            {#if exchange.request !== null}
              <p class="request" lang={exchange.lang}>{exchange.request}</p>
            {/if}
            <p class="answer" lang={exchange.lang}>{shownText(exchange.answer)}</p>
          </li>
        {/each}
      </ol>
      <button
        type="button"
        class="history text-label"
        tabindex={vis.list ? 0 : -1}
        onclick={onhistory}
      >
        {texts.exchanges.allHistory}
      </button>
    </div>
  </aside>
{/if}

<style>
  /* Sits in the right-hand panel slot without affecting the central core or
     the bottom answer. The handle sits immediately above `--exchanges-top`
     so it never covers the Activity panel when Activity is visible. */
  .exchanges {
    --handle-height: 28px;
    --handle-gap: var(--space-4);
    position: absolute;
    right: var(--exchanges-margin);
    top: calc(var(--exchanges-top) - var(--handle-height) - var(--handle-gap));
    width: var(--exchanges-width);
    max-width: calc(100% - 2 * var(--exchanges-margin));
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--handle-gap);
    pointer-events: none;
  }

  .exchanges[hidden] {
    display: none;
  }

  .handle {
    pointer-events: auto;
    box-sizing: border-box;
    height: var(--handle-height);
    display: inline-flex;
    align-items: center;
    line-height: 1;
    padding: 0 var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface);
    color: var(--color-text-muted);
    cursor: pointer;
    transition:
      color var(--duration-switch) var(--ease-fade),
      border-color var(--duration-switch) var(--ease-fade),
      background-color var(--duration-switch) var(--ease-fade);
  }

  .handle:hover {
    color: var(--color-text);
    border-color: var(--color-line);
    background: var(--color-accent-fill);
  }

  .panel {
    position: relative;
    pointer-events: auto;
    width: 100%;
    max-height: var(--exchanges-max-height, none);
    box-sizing: border-box;
    padding: var(--space-12) var(--space-16);
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    background: var(--color-surface);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    opacity: 1;
    visibility: visible;
    transition:
      opacity var(--duration-word) var(--ease-fade),
      visibility 0s linear 0s;
  }

  /* Bridges the gap between the handle and the visible panel so moving the
     pointer down from the handle into the list never fires `mouseleave` on
     the `pointer-events: none` container; inherits `pointer-events: none`
     when faded. */
  .panel::before {
    content: "";
    position: absolute;
    bottom: 100%;
    left: 0;
    right: 0;
    height: var(--handle-gap);
  }

  .panel.opaque {
    border-color: var(--color-line);
    box-shadow: var(--shadow-card);
  }

  .panel.faded {
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transition:
      opacity var(--duration-word) var(--ease-fade),
      visibility 0s linear var(--duration-word);
  }

  .panel.still,
  .panel.still.faded,
  .exchanges.still .handle,
  .exchanges.still .history {
    transition: none;
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .item + .item {
    padding-top: var(--space-8);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .request {
    margin: 0 0 var(--space-4);
    font-size: var(--text-body);
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .answer {
    margin: 0;
    font-size: var(--text-body);
    line-height: var(--leading-list);
    color: var(--color-text-soft);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .history {
    min-height: var(--target-compact);
    flex: none;
    align-self: flex-end;
    padding: var(--space-4) var(--space-8);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--color-accent);
    cursor: pointer;
    transition:
      color var(--duration-switch) var(--ease-fade),
      background-color var(--duration-switch) var(--ease-fade);
  }

  .history:hover {
    color: var(--color-text);
    background: var(--color-accent-fill);
  }
</style>
