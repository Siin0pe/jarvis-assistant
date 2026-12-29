<script lang="ts">
  // The large card of one action (JAR-531), over the central core: what was
  // asked, small; what acts, large; then « En cours » with the step, or the
  // action's receipt. It shows what `card.ts` read from the store and says
  // nothing of its own. The same card goes from one state to the next, so a
  // focus on its button stays. Not announced: the receipt under the answer
  // already is.
  import { untrack } from "svelte";
  import type { Clock } from "../../clock";
  import { AT_REST, ENTER, frameMotion } from "../../popups/motion";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import ReceiptLine from "../../ui/ReceiptLine.svelte";
  import StatusBadge from "../../ui/StatusBadge.svelte";
  import { FrameTime } from "../answer/frames.svelte";
  import type { CardPlace } from "../stage";
  import type { ActionCardView } from "./card";

  let {
    card,
    place,
    clock,
    still,
    onclose,
  }: {
    card: ActionCardView;
    place: CardPlace;
    clock: Clock;
    /** No motion (`still.ts`). */
    still: boolean;
    onclose: () => void;
  } = $props();

  const id = $props.id();
  // The clock of a window does not change: read once.
  const frame = new FrameTime(untrack(() => clock));
  const openedAtMs = $derived(card.openedAtMs ?? Number.NEGATIVE_INFINITY);
  // The frame's time is behind until the first frame: a card that opens later still moves.
  const moving = $derived(!still && frame.now < openedAtMs + ENTER.durationMs);
  const motion = $derived(moving ? frameMotion({ openedAtMs, closedAtMs: null }, frame.now, false) : AT_REST);

  $effect(() => {
    if (moving) return frame.run();
  });
</script>

<section
  class="card chamfered {card.outcome ?? 'running'}"
  class:compact={place.compact}
  aria-labelledby="{id}-name"
  style:top="{place.centreY}px"
  style:width="{place.width}px"
  style:max-height="{place.maxHeight}px"
  style:opacity={motion.opacity}
  style:--lower="{motion.offsetPx}px"
>
  {#if card.request !== null}
    <p class="request" lang={card.lang}>{texts.quoted(card.request)}</p>
  {/if}
  <h2 id="{id}-name" class="name text-display" lang={card.name.lang}>{card.name.text}</h2>
  <p class="result">
    {#if card.outcome === null}
      <StatusBadge badge="working" {still} /> <span lang={card.lang}>{card.text}</span>
    {:else}
      <ReceiptLine text={card.text} lang={card.lang} outcome={card.outcome} cut />
    {/if}
  </p>
  <Button size="compact" onclick={onclose}>{texts.popups.close}</Button>
</section>

<style>
  .card {
    box-sizing: border-box;
    position: absolute;
    left: 50%;
    transform: translate(-50%, calc(-50% + var(--lower)));
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-16);
    padding: var(--space-32) var(--space-24);
    text-align: center;
    filter: drop-shadow(var(--shadow-card));
  }

  /* The edge takes the receipt mark's color; a forced-colors mode keeps its own. */
  @media (forced-colors: none) {
    .card.done::before {
      background: var(--color-success);
    }

    .card.failed::before,
    .card.refused::before {
      background: var(--color-warning);
    }
  }

  /* A long text ends in an ellipsis: the whole request and receipt are in
     the answer's panel. How the action ended comes first (`cut`). */
  .request,
  .name,
  .result {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: var(--lines);
    line-clamp: var(--lines);
    overflow: hidden;
    flex-shrink: 0;
    max-width: 100%;
    margin: 0;
    overflow-wrap: anywhere;
    /* No closing quote alone on its line. */
    text-wrap: balance;
  }

  .request {
    --lines: 2;
    font-size: var(--text-small);
    line-height: var(--leading-body);
    color: var(--color-text-muted);
  }

  .name {
    --lines: 2;
  }

  .result {
    --lines: 2;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .compact {
    gap: var(--space-8);
    padding: var(--space-12) var(--space-16);
  }

  .compact .request {
    --lines: 1;
  }

  .compact .name {
    font-size: var(--text-title);
  }
</style>
