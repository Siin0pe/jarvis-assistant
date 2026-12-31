<script lang="ts">
  // The approval card in place: it opens on `permission.request`
  // and closes on `permission.decision`, never by itself; a click only sends
  // `permission.decide`, and the card waits for the core's decision to
  // leave. Its entrance and exit run on the store's clock (`Ticker`), so a
  // demo capture shows the frame of its instant.
  import { onDestroy, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Lang } from "../protocol/Lang";
  import type { PermissionRequest } from "../protocol/PermissionRequest";
  import type { UserDecision } from "../protocol/UserDecision";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import { texts } from "../texts";
  import ApprovalCard from "./ApprovalCard.svelte";
  import { ENTER_MS, LEAVE_MS, progress } from "./card";
  import { Ticker } from "./ticker.svelte";

  let {
    store,
    send,
    keepTypingFocus = false,
    onunfocused,
    ondrawn,
  }: {
    store: HudStore;
    send: Send;
    /** Leaves the focus on a filled text field or a shortcut being recorded. */
    keepTypingFocus?: boolean;
    /** Reports whether the card opened without taking the focus, then `false` on exit. */
    onunfocused?: (unfocused: boolean) => void;
    /** Reports whether a card is on the screen, the one leaving included. */
    ondrawn?: (drawn: boolean) => void;
  } = $props();

  // The store is the window's for its whole life.
  const ticker = new Ticker(untrack(() => store.clock));
  onDestroy(() => ticker.stop());

  // Follows the system preference as it changes, and the core's setting (ENF-07).
  const reduced = $derived(stillMotion(store.state.settings?.reducedMotion));

  const turn = $derived(store.state.turn);
  const open = $derived(turn?.permission ?? null);
  // The card last shown, kept while it leaves after its answer.
  let last: PermissionRequest | null = $state(null);
  // The turn's language, kept with its card: the next turn may start while it leaves.
  let lang: Lang | undefined = $state();
  let busy = $state(false);
  let error: string | null = $state(null);

  $effect(() => {
    if (open !== null && open !== last) {
      last = open;
      lang = turn?.lang;
      busy = false;
      error = null;
    }
  });

  // From the card's request, then from its answer: where it stands. An answer
  // during the entry leaves from where the entry had got to.
  const shown = $derived.by(() => {
    if (reduced) return open === null ? 0 : 1;
    const now = ticker.now;
    if (open !== null) return progress(now, turn?.permissionAtMs ?? now, ENTER_MS);
    const decided = turn?.decidedAtMs ?? null;
    if (last === null || decided === null) return 0;
    const reached = progress(decided, turn?.permissionAtMs ?? Number.NEGATIVE_INFINITY, ENTER_MS);
    return reached * (1 - progress(now, decided, LEAVE_MS));
  });

  // Runs again on a new card or answer only: the ticker's writes are not
  // its dependencies.
  $effect(() => {
    if (reduced) return;
    const opened = open !== null ? turn?.permissionAtMs : null;
    const decided = turn?.decidedAtMs;
    untrack(() => {
      if (opened != null) ticker.runUntil(opened + ENTER_MS);
      else if (decided != null) ticker.runUntil(decided + LEAVE_MS);
    });
  });

  const card = $derived(open ?? (shown > 0 ? last : null));
  $effect(() => ondrawn?.(card !== null));

  async function answer(decision: UserDecision): Promise<void> {
    if (open === null || busy) return;
    busy = true;
    error = null;
    try {
      const outcome = await send({ type: "permission.decide", planId: open.plan.id, decision, rejected: [] });
      if (outcome.status === "rejected") error = texts.approval.refused;
    } catch {
      error = texts.approval.unsent;
    }
    // Accepted: the card stays until `permission.decision` closes it.
    busy = error === null && open !== null;
  }
</script>

{#if card !== null}
  {#key card.plan.id}
    <ApprovalCard
      request={card}
      {lang}
      listening={store.state.listen?.value === "active"}
      onanswer={(decision) => void answer(decision)}
      {shown}
      busy={busy || open === null}
      {error}
      {keepTypingFocus}
      {onunfocused}
    />
  {/key}
{/if}
