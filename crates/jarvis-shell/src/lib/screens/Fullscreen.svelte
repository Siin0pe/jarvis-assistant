<script lang="ts">
  // The full screen: the header with the clock, the model's state
  // and the corner actions, the function chips on the side, each opening its
  // function's window, and the telemetry with the
  // keyboard hints. At the bottom, the request and the
  // answer word by word, the keyboard entry and « Arrêter ». The
  // approval card waits at the bottom right, as near the orb.
  // Behind them, the central core and its panels, fed by
  // the same store in the app as in the demo. The core's notices
  // pile up at the top right, with their buttons, and a downloaded update's
  // with them; while it waits, the gear leads to « Mises à jour ».
  import { onDestroy, type Snippet, untrack } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import { send as coreSend, type Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import Answer from "../fullscreen/answer/Answer.svelte";
  import Composer from "../fullscreen/answer/Composer.svelte";
  import ExpandAnswer from "../fullscreen/answer/ExpandAnswer.svelte";
  import { canAnswer } from "../fullscreen/answer/entry";
  import Stage from "../fullscreen/FullScreen.svelte";
  import { CHIPS_FROM_BOTTOM, stageOffset, stageScale } from "../fullscreen/stage";
  import FunctionChips from "../fullscreen/edges/FunctionChips.svelte";
  import Header from "../fullscreen/edges/Header.svelte";
  import Telemetry from "../fullscreen/edges/Telemetry.svelte";
  import { machineClock } from "../fullscreen/edges/clock";
  import { activeFunction, functionChips, loadPlugins, unlisted } from "../fullscreen/edges/functions";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import { readyVersion } from "../notices/update";
  import { currentKeySystem } from "../platform";
  import { keyHints, startsPushToTalk } from "../fullscreen/keys";
  import type { Navigator } from "../nav/navigator.svelte";
  import { DEFAULT_SECTION } from "../nav/screen";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";

  let {
    nav,
    children,
    store = null,
    send,
    draft,
    wallClock = machineClock,
  }: {
    nav: Navigator;
    /** The core's state; `null` until the bridge feeds one. */
    store?: HudStore | null;
    /**
     * Sends the card's answer, and the keyboard entry's commands. The card
     * shows only when it is given; the entry uses the core's
     * `send` without it.
     */
    send?: Send;
    /** Opens the keyboard entry with this text (the demo's typing). */
    draft?: string;
    /** The header clock's time; the demo stops it. */
    wallClock?: Clock;
    /** What the full screen shows between its frame's parts. */
    children?: Snippet;
  } = $props();

  const turn = $derived(store?.state.turn ?? null);
  // The system's preference or the core's setting, whichever asks (ENF-07).
  const reducedMotion = $derived(stillMotion(store?.state.settings?.reducedMotion));
  const system = currentKeySystem();
  const hints = $derived(keyHints(store?.state.shortcuts ?? null, system));

  /** Whether Space is held for push to talk: one press per hold. */
  let talking = false;

  /** Space starts a request: once, and never on a control it operates. */
  function onpttkeydown(event: KeyboardEvent): void {
    if (event.repeat || event.defaultPrevented || talking || !startsPushToTalk(event)) return;
    talking = true;
    tellPushToTalk(true);
  }

  /** Space ends the request where the audio stops. */
  function onpttkeyup(event: KeyboardEvent): void {
    if (event.key === " ") release();
  }

  /** A window that loses the focus, or a screen left, sees no key release. */
  function release(): void {
    if (!talking) return;
    talking = false;
    tellPushToTalk(false);
  }

  /** The key state to the core; the HUD has no place to show its refusal. */
  function tellPushToTalk(pressed: boolean): void {
    void (send ?? coreSend)({ type: "voice.ptt", pressed }).catch((error: unknown) => {
      console.error("push to talk did not reach the core", error);
    });
  }

  // Another screen may come while the key is held (`ui.show`, Escape): its
  // release would never be seen, the microphone left in push to talk.
  onDestroy(release);

  /** The chips say they load (`aria-busy`) until the first answer of `plugin.list`. */
  let loading = $state(true);
  /** The core's plugins; `null` while unknown (loading, refused, out of reach). */
  let listed: PluginInfo[] | null = $state(null);
  let closed = false;

  function list(): void {
    void loadPlugins(send ?? coreSend).then((plugins) => {
      if (closed) return;
      listed = plugins;
      loading = false;
    });
  }

  $effect(() => {
    list();
    return () => void (closed = true);
  });

  const hud = $derived(store?.state ?? null);
  // A fresh store reads the recorded settings in its first snapshot:
  // before it comes, nothing is shown from a setting we do not know.
  const lang = $derived(hud?.settings?.language ?? "fr");
  const plugins = $derived(listed ?? []);
  const states = $derived(hud?.plugins ?? {});
  const chips = $derived(functionChips(plugins, states));
  // A plugin started since the list was read: read it again, once per change.
  const missing = $derived(listed !== null && unlisted(listed, states).length > 0);
  $effect(() => {
    if (missing) untrack(list);
  });
  const active = $derived(activeFunction(hud?.turn ?? null));
  let height = $state(900);
  const scale = $derived(stageScale(height));
  const offset = $derived(stageOffset(height));
  // A window either shrinks the core or moves it down, never both.
  const place = $derived(offset > 0 ? `translateY(${offset}px)` : scale === 1 ? null : `scale(${scale})`);
  // Shown only when the core says so: a setting not yet known counts as off.
  const showTelemetry = $derived(hud?.settings?.showTelemetry === true);
  const updateReady = $derived(readyVersion(hud?.update ?? null) !== null);
</script>

<svelte:window onkeydown={onpttkeydown} onkeyup={onpttkeyup} onblur={release} />

<div class="fullscreen" bind:clientHeight={height} style:--chips-from-bottom="{CHIPS_FROM_BOTTOM}px">
  {#if store !== null}
    <!-- First, so the edges below paint over it. -->
    <div class="stage" style:transform={place}><Stage {store} framed /></div>
  {/if}

  <Header
    {lang}
    model={hud?.model ?? null}
    {wallClock}
    onsettings={() => nav.open({ name: "settings", section: updateReady ? "updates" : DEFAULT_SECTION })}
    onhistory={() => nav.open({ name: "history" })}
    {hints}
    {updateReady}
  />

  {#if children !== undefined}
    <div class="content">{@render children()}</div>
  {/if}

  <div class="side" aria-busy={loading}>
    <FunctionChips {chips} {active} onfunction={(plugin) => nav.open({ name: "function", plugin })} />
  </div>

  <div class="bottom">
    {#if store !== null}
      <Answer {turn} clock={store.clock} {reducedMotion} />
    {/if}
  </div>

  {#if store !== null && send !== undefined}
    <div class="approval">
      <Approval {store} {send} />
    </div>
  {/if}

  {#if store !== null}
    <div class="notices">
      <NoticeStack notices={store.state.notices} {send} actions update={store.state.update} />
    </div>
  {/if}

  <footer class="text-caption">
    {#if showTelemetry}
      <Telemetry tick={hud?.telemetry ?? null} history={hud?.history ?? []} {lang} />
    {:else}
      <span></span>
    {/if}
    {#if store !== null}
      <!-- Typing waits for the bridge to show what it starts. -->
      <Composer {turn} send={send ?? coreSend} ready={canAnswer(hud?.model ?? null)} {draft} />
    {:else}
      <span></span>
    {/if}
    {#if store !== null}
      <ExpandAnswer {turn} />
    {:else}
      <span></span>
    {/if}
  </footer>
</div>

<style>
  .fullscreen {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: radial-gradient(
      circle at 50% 45%,
      var(--color-bg-glow-center),
      var(--color-bg-glow-mid) 45%,
      var(--color-bg) 80%
    );
  }

  /* Shrunk from the top centre on a window lower than the core needs, so
     it ends above the chips; moved down on a higher one, so it sits midway
     between the header and the chips (`stage.ts`). */
  .stage {
    position: absolute;
    inset: 0;
    transform-origin: 50% 0;
  }

  .content {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    top: 140px;
    bottom: var(--chips-from-bottom);
    overflow: auto;
  }

  /* The chips `CHIPS_FROM_BOTTOM` above the bottom whatever the window's
     height, so the request's box and the answer's, each of a fixed number
     of lines, never reach the footer. */
  .bottom {
    position: absolute;
    left: max(var(--space-56), calc(50% - 420px));
    right: max(var(--space-56), calc(50% - 420px));
    top: calc(100% - var(--chips-from-bottom));
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-12);
  }

  /* The functions' buttons, small, on the left side, midway down. */
  .side {
    position: absolute;
    left: var(--space-24);
    top: 50%;
    transform: translateY(-50%);
  }

  .approval {
    position: absolute;
    right: var(--space-40);
    bottom: 140px;
  }

  .notices {
    position: absolute;
    right: var(--space-56);
    top: 120px;
  }

  footer {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    /* Low enough that the two lines of telemetry stay under the
       longest answer's box. */
    bottom: var(--space-12);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: var(--space-24);
  }

</style>
