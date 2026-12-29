<script lang="ts">
  // The full screen: the header with the clock, the model's state
  // and the corner actions, the bar of functions on the side the settings
  // say, each icon opening its function's window over the full screen,
  // and the telemetry with the keyboard hints. At the bottom, the request and the
  // answer word by word, the microphone, the
  // keyboard entry and « Arrêter ». The
  // approval card waits at the bottom right, as near the orb.
  // Behind them, the central core and its panels, fed by
  // the same store in the app as in the demo. Over the core, the large card
  // of the action Jarvis is doing or has just done, until the next turn or
  // its « Fermer » (JAR-531). The core's notices
  // pile up at the top right, with their buttons, and a downloaded update's
  // with them; while it waits, the gear leads to « Mises à jour ». Beside the
  // keyboard entry, a button cuts Jarvis's voice and restores it.
  // The minimal view (`display.minimalView`, Ctrl+E) keeps the orb, the
  // request and the answer, with what asks for the user: the card, the
  // messages, the model's state, a microphone that is cut, missing or failed.
  // The functions' windows and the recent exchanges are hidden, never
  // unmounted, and the answer and the draft stay as they are: nothing is lost.
  import { onDestroy, tick, type Snippet, untrack } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import { send as coreSend, type Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import { storedClosed } from "../closed";
  import ActionCard from "../fullscreen/action/ActionCard.svelte";
  import { actionCard } from "../fullscreen/action/card";
  import Answer from "../fullscreen/answer/Answer.svelte";
  import Composer from "../fullscreen/answer/Composer.svelte";
  import { canAnswer } from "../fullscreen/answer/entry";
  import Stage from "../fullscreen/FullScreen.svelte";
  import { coreMode } from "../fullscreen/core/mode";
  import RecentExchanges from "../fullscreen/exchanges/RecentExchanges.svelte";
  import { linkPoints } from "../fullscreen/links";
  import { activityRows } from "../fullscreen/panels/activity";
  import {
    NARROW_PANELS,
    NOTICES,
    PANEL_MIN_TOP,
    cardPlace,
    chipsFromBottom,
    narrowCore,
    noticesWidth,
    panelMaxHeight,
    panelTop,
    stageOffset,
    stageScale,
  } from "../fullscreen/stage";
  import { answerLines } from "../fullscreen/answer/size";
  import FunctionBar from "../fullscreen/edges/FunctionBar.svelte";
  import Header from "../fullscreen/edges/Header.svelte";
  import Telemetry from "../fullscreen/edges/Telemetry.svelte";
  import VoiceOutput from "../fullscreen/edges/VoiceOutput.svelte";
  import { machineClock } from "../fullscreen/edges/clock";
  import { activeFunction, functionEntries, loadPlugins, unlisted, windowed } from "../fullscreen/edges/functions";
  import Suggestions from "../fullscreen/Suggestions.svelte";
  import { suggestionsFor } from "../fullscreen/suggestions";
  import FunctionWindow from "../function-window/FunctionWindow.svelte";
  import { besideIcon, fit, inside, type Point, WindowPlaces } from "../function-window/place";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import { noticeVersion, readyVersion, storedClosedVersion } from "../notices/update";
  import { currentKeySystem } from "../platform";
  import { keyHints, startsPushToTalk, togglesMinimalView } from "../fullscreen/keys";
  import { pushToTalk } from "../fullscreen/microphone/hold";
  import Microphone from "../fullscreen/microphone/Microphone.svelte";
  import type { Navigator } from "../nav/navigator.svelte";
  import { DEFAULT_SECTION } from "../nav/screen";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { current } from "../settings/connections";
  import { DisplayChoice } from "../settings/display.svelte";
  import { isRunning } from "../stores/hud";
  import type { HudStore } from "../stores/hud.svelte";
  import { processorName } from "./journey/machine";
  import { stillMotion } from "../still";
  import { ownerName } from "../tool-owner";

  let {
    nav,
    children,
    store = null,
    send,
    draft,
    attached,
    wallClock = machineClock,
    appearance = "dark",
    page,
    places = new WindowPlaces(),
    listen,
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
    /** The files of that text. */
    attached?: readonly string[];
    /** The header clock's time; the demo stops it. */
    wallClock?: Clock;
    /** What the full screen shows between its frame's parts. */
    children?: Snippet;
    /** The theme drawn, which the functions' pages follow. */
    appearance?: string;
    /** Where the functions' pages are served, when not the shell's scheme (the demo). */
    page?: (plugin: PluginInfo) => string | null;
    /** Where the user left each function's window. */
    places?: WindowPlaces;
    /** Hears the core's events for the functions' pages; the store's when not given (the demo plays its own). */
    listen?: (listener: (envelope: EventEnvelope) => void) => () => void;
  } = $props();

  const turn = $derived(store?.state.turn ?? null);
  // The system's preference or the core's setting, whichever asks (ENF-07).
  const reducedMotion = $derived(stillMotion(store?.state.settings?.reducedMotion));
  const system = currentKeySystem();
  /** The microphone's mode; `null` until the core said it. */
  const voiceMode = $derived(store?.state.voiceMode ?? null);
  const hints = $derived(keyHints(store?.state.shortcuts ?? null, system, voiceMode));

  /** Space and the held button: the core hears one press, one release. */
  const hold = pushToTalk((command) => (send ?? coreSend)(command));

  /** Space starts a request: once, never on a control it operates, nor on a microphone the user cut. */
  function onpttkeydown(event: KeyboardEvent): void {
    if (event.repeat || event.defaultPrevented || voiceMode === "muted" || !startsPushToTalk(event)) return;
    hold.press();
  }

  /** Space ends the request where the audio stops. */
  function onpttkeyup(event: KeyboardEvent): void {
    if (event.key === " ") hold.release();
  }

  const display = new DisplayChoice(
    (command) => (send ?? coreSend)(command),
    () => store?.state.settings ?? null,
  );
  const minimal = $derived(display.shown?.minimalView === true);
  /** The minimal view shows the microphone only when nobody would hear. */
  const micShown = $derived(
    !minimal || voiceMode === "muted" || store?.state.voice?.state === "no_device" || store?.state.voice?.state === "failed",
  );

  // A refusal is about the view it was asked on.
  $effect(() => {
    void minimal;
    display.clearProblem();
  });

  function toggleMinimal(): void {
    void display.choose("minimalView", { minimalView: !minimal });
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented || !togglesMinimalView(event, system)) return onpttkeydown(event);
    event.preventDefault();
    if (!event.repeat) toggleMinimal();
  }

  /** Gives the heading the focus that what left held, unless something else took it (the approval card). */
  async function keepFocus(): Promise<void> {
    await tick();
    if (document.activeElement === null || document.activeElement === document.body) focusHeading();
  }

  /** The hidden heading, where a screen reader landed. */
  function focusHeading(): void {
    root?.querySelector<HTMLElement>("h1")?.focus();
  }

  // Another screen may come while the key is held (`ui.show`, Escape): its
  // release would never be seen, the microphone left in push to talk.
  onDestroy(hold.release);

  /** The bar says it loads (`aria-busy`) until the first answer of `plugin.list`. */
  let loading = $state(true);
  /** The core's plugins; `null` while unknown (loading, refused, out of reach). */
  let listed: PluginInfo[] | null = $state(null);
  /** The connections recorded, `null` until read; their state follows the store. */
  let listedConnections: ConnectionInfo[] | null = $state(null);
  /** The permissions read at opening; `null` when unreadable, so nothing is suggested. */
  let permissions: PermissionSettings | null = $state(null);
  let closed = false;
  let pluginsGen = 0;
  let connectionsGen = 0;

  function list(): void {
    const gen = ++pluginsGen;
    void loadPlugins(send ?? coreSend).then((plugins) => {
      if (closed || gen !== pluginsGen) return;
      // A read that fails keeps the list shown, and the windows it holds open.
      listed = plugins ?? listed;
      loading = false;
    });
  }

  async function readConnections(): Promise<void> {
    const gen = ++connectionsGen;
    try {
      const outcome = await (send ?? coreSend)({ type: "connection.list" });
      if (closed || gen !== connectionsGen) return;
      listedConnections = outcome.status === "connections" ? outcome.connections : (listedConnections ?? []);
    } catch {
      if (!closed && gen === connectionsGen) listedConnections ??= [];
    }
  }

  async function readPermissions(): Promise<void> {
    try {
      const outcome = await (send ?? coreSend)({ type: "permission.settings" });
      if (closed) return;
      permissions = outcome.status === "permission_settings" ? outcome.settings : null;
    } catch {
      if (!closed) permissions = null;
    }
  }

  $effect(() => {
    list();
    void readConnections();
    void readPermissions();
    return () => void (closed = true);
  });

  const hud = $derived(store?.state ?? null);
  let seenReload = untrack(() => store?.state.reloaded ?? null);
  // After lost events, the store cleared `plugins` and `connections`: read both lists again.
  $effect(() => {
    const reloaded = hud?.reloaded ?? null;
    if (reloaded === null || reloaded === seenReload) return;
    seenReload = reloaded;
    untrack(() => {
      list();
      void readConnections();
    });
  });
  const partial = $derived(hud !== null && hud.listen?.value === "active" ? (hud.partial ?? "") : "");
  const mode = $derived(hud === null ? "rest" : coreMode(hud));
  // A fresh store reads the recorded settings in its first snapshot:
  // before it comes, nothing is shown from a setting we do not know.
  const lang = $derived(hud?.settings?.language ?? "fr");
  const plugins = $derived(listed ?? []);
  const states = $derived(hud?.plugins ?? {});
  const connections = $derived(current(listedConnections ?? [], hud?.connections ?? {}));
  const suggestions = $derived(
    permissions === null ? [] : suggestionsFor(plugins, states, connections, permissions, lang),
  );
  const showSuggestions = $derived(
    store !== null &&
      hud !== null &&
      !minimal &&
      canAnswer(hud.model) &&
      (mode === "rest" || mode === "paused") &&
      suggestions.length > 0,
  );
  // What the view hides or drops may hold the focus.
  $effect(() => {
    void voiceMode;
    void micShown;
    if (!minimal) return;
    const held = document.activeElement;
    if (held === null || held === document.body || !held.isConnected || held.closest("[hidden]")) focusHeading();
  });
  const entries = $derived(functionEntries(plugins, states, hud?.settings?.language));
  const side = $derived(hud?.settings?.functionBar ?? "left");
  // A plugin started since the list was read: read it again, once per change.
  const missing = $derived(listed !== null && unlisted(listed, states).length > 0);
  $effect(() => {
    if (missing) untrack(list);
  });
  // The same for an account linked since: without it, no suggestion of it.
  const unread = $derived(
    listedConnections !== null &&
      Object.entries(hud?.connections ?? {}).some(
        ([id, state]) => state !== null && !listedConnections?.some((info) => info.connection.id === id),
      ),
  );
  $effect(() => {
    if (unread) untrack(() => void readConnections());
  });
  const active = $derived(activeFunction(hud?.turn ?? null));
  // The card closed last stays closed when this screen comes back.
  const closedCard = storedClosed("jarvis.action.closed");
  let closedAction = $state(closedCard.read());
  const action = $derived(actionCard(turn, (id) => ownerName(id, plugins, connections, lang)));
  const showAction = $derived(action !== null && !minimal && action.key !== closedAction);

  function closeAction(key: string): void {
    closedAction = key;
    closedCard.write(key);
  }

  let height = $state(900);
  let width = $state(1440);
  let root: HTMLDivElement | undefined = $state();
  // A suggestion or the action's card holding the focus gives it back to the
  // title as it goes: read before it leaves the page, so a focus elsewhere or
  // nowhere stays there.
  $effect.pre(() => {
    const leaving = [showSuggestions ? null : ".suggestions", showAction ? null : ".action-card"];
    const held = leaving.some((left) => left !== null && root?.querySelector(left)?.contains(document.activeElement));
    if (held) void keepFocus();
  });

  /** The open windows, in the order they opened, each at its top left corner. */
  let windows: { id: PluginId; at: Point }[] = $state([]);
  /**
   * The open windows from the back to the front: the last one is on top.
   * Drawn as `z-index`, never by reordering the windows: a frame moved in
   * the page loads its page again.
   */
  let stack: PluginId[] = $state([]);
  const room = $derived({ width, height });
  const size = $derived(fit(room));
  // A function turned off takes its window with it.
  const shown = $derived(
    windows.flatMap((w) => {
      const plugin = windowed(plugins, states).find((p) => p.manifest.plugin.id === w.id);
      return plugin === undefined ? [] : [{ ...w, plugin, at: inside(w.at, size, room) }];
    }),
  );

  /**
   * Opens `id`'s window where it was left, or beside its icon; closes it
   * when open.
   */
  function toggle(id: PluginId, button: HTMLElement): void {
    if (windows.some((w) => w.id === id)) {
      close(id);
      return;
    }
    const base = root?.getBoundingClientRect() ?? { left: 0, top: 0 };
    const icon = button.getBoundingClientRect();
    const box = { x: icon.left - base.left, y: icon.top - base.top, width: icon.width, height: icon.height };
    const at = places.get(id) ?? besideIcon(side, box, size, room);
    windows = [...windows, { id, at: inside(at, size, room) }];
    stack = [...stack, id];
  }

  /** Closes `id`'s window and gives the focus back to its icon. */
  function close(id: PluginId): void {
    windows = windows.filter((w) => w.id !== id);
    stack = stack.filter((s) => s !== id);
    root?.querySelector<HTMLElement>(`.bar [data-plugin="${CSS.escape(id)}"]`)?.focus();
  }

  function front(id: PluginId): void {
    if (stack.at(-1) !== id) stack = [...stack.filter((s) => s !== id), id];
  }

  function move(id: PluginId, to: Point): void {
    windows = windows.map((w) => (w.id === id ? { id, at: inside(to, size, room) } : w));
  }

  function nudge(id: PluginId, by: Point): void {
    windows = windows.map((w) => (w.id === id ? { id, at: inside({ x: w.at.x + by.x, y: w.at.y + by.y }, size, room) } : w));
  }

  function moved(id: PluginId): void {
    const kept = windows.find((w) => w.id === id);
    if (kept !== undefined) places.set(id, kept.at);
  }
  // Too narrow for the panels to be linked, on a window that shrinks the
  // core: the panels keep their own size, and only the core shrinks to fit
  // between them. A tall window keeps the mockup's sizes.
  const narrow = $derived(width > 0 && linkPoints("right", width) === null);
  const smallCore = $derived(narrow && stageScale(height) < 1 ? narrowCore(width, height) : null);
  const scale = $derived(smallCore === null ? stageScale(height) : 1);
  const offset = $derived(smallCore === null ? stageOffset(height) : 0);
  const actionPlace = $derived(cardPlace(width, height, smallCore));
  const panelsTop = $derived(smallCore === null ? panelTop(height) : PANEL_MIN_TOP);
  const panelsMaxHeight = $derived(
    smallCore === null ? panelMaxHeight(height) : Math.max(0, height - chipsFromBottom(height) - PANEL_MIN_TOP),
  );
  // Screen-space geometry of the right-hand panel slot for recent exchanges.
  const exchangesTop = $derived(offset + panelsTop * scale);
  const exchangesMaxHeight = $derived(panelsMaxHeight === null ? null : panelsMaxHeight * scale);
  const hasActivity = $derived(activityRows(hud?.turn ?? null, lang).rows.length > 0);
  // A window either shrinks the core or moves it down, never both.
  const place = $derived(offset > 0 ? `translateY(${offset}px)` : scale === 1 ? null : `scale(${scale})`);
  // Shown only when the core says so: a setting not yet known counts as off.
  const showTelemetry = $derived(hud?.settings?.showTelemetry === true);
  // Read once by the core at start; shown as the journey's machine step does.
  const processor = $derived(processorName(hud?.onboarding?.machine?.processor?.name ?? ""));
  const updateReady = $derived(readyVersion(hud?.update ?? null) !== null);
  let closedUpdate = $state<string | null>(storedClosedVersion.read());
  const updateNoticeShown = $derived(send !== undefined && noticeVersion(hud?.update ?? null, closedUpdate) !== null);
  // Shown only when the core says the line is not hidden, as the telemetry.
  const upcoming = $derived(hud?.settings?.display.hideUpcoming === false ? hud.upcoming : null);
  const exchangesBlocked = $derived(
    hud?.turn?.permission != null || (hud?.notices.length ?? 0) > 0 || updateNoticeShown,
  );
  let exchangesOverActivity = $state(false);
</script>

<svelte:window {onkeydown} onkeyup={onpttkeyup} onblur={hold.release} />

<div
  class="fullscreen"
  bind:this={root}
  bind:clientHeight={height}
  bind:clientWidth={width}
  style:--chips-from-bottom="{chipsFromBottom(height)}px"
>
  {#if store !== null}
    <!-- First, so the edges below paint over it. -->
    <div class="stage" style:transform={place}>
      <Stage
        {store}
        framed
        panelTop={panelsTop}
        panelMaxHeight={panelsMaxHeight}
        hideActivity={exchangesOverActivity}
        hidePanels={minimal}
        narrowCore={smallCore}
      />
    </div>
  {/if}

  <Header
    {lang}
    model={hud?.model ?? null}
    {wallClock}
    onsettings={() => nav.open({ name: "settings", section: updateReady ? "updates" : DEFAULT_SECTION })}
    onhistory={() => nav.open({ name: "history" })}
    onreduce={() => void nav.reduce()}
    {hints}
    onminimal={store === null ? undefined : toggleMinimal}
    {minimal}
    problem={display.problem?.text ?? null}
    {updateReady}
    {upcoming}
    weather={hud?.weather ?? null}
  />

  {#if children !== undefined}
    <div class="content">{@render children()}</div>
  {/if}

  {#if store !== null && hud !== null}
    <RecentExchanges
      exchanges={hud.exchanges}
      currentTurnId={hud.turn?.id ?? null}
      active={isRunning(hud.turn) || hud.speaking.value}
      lastActivityAtMs={hud.lastActivityAtMs}
      clock={store.clock}
      {reducedMotion}
      blocked={exchangesBlocked}
      activityShown={hasActivity}
      {narrow}
      column={smallCore === null ? undefined : NARROW_PANELS}
      hidden={minimal}
      topPx={exchangesTop}
      maxHeightPx={exchangesMaxHeight}
      onhistory={() => nav.open({ name: "history" })}
      onrecall={(recalled) => (exchangesOverActivity = recalled)}
    />
  {/if}

  <div class="side {side}" aria-busy={loading} hidden={minimal}>
    <FunctionBar {side} {entries} {active} open={windows.map((w) => w.id)} ontoggle={toggle} />
  </div>

  {#if store !== null && action !== null && showAction && actionPlace !== null}
    <div class="action-card">
      <ActionCard
        card={action}
        place={actionPlace}
        clock={store.clock}
        still={reducedMotion}
        onclose={() => closeAction(action.key)}
      />
    </div>
  {/if}

  <div class="bottom">
    {#if store !== null}
      <Answer {turn} {partial} clock={store.clock} {reducedMotion} lines={answerLines(height)} />
      {#if showSuggestions}
        <Suggestions {suggestions} send={send ?? coreSend} />
      {/if}
    {/if}
  </div>

  {#each shown as open (open.id)}
    <div class="window" style:z-index={stack.indexOf(open.id) + 1} hidden={minimal}>
      <FunctionWindow
        plugin={open.plugin}
        at={open.at}
        {size}
        send={send ?? coreSend}
        listen={listen ?? ((listener) => store?.listen(listener) ?? (() => {}))}
        {lang}
        {appearance}
        {page}
        onmove={(to) => move(open.id, to)}
        onnudge={(by) => nudge(open.id, by)}
        onmoved={() => moved(open.id)}
        onclose={() => close(open.id)}
        onfront={() => front(open.id)}
        onopen={(place) => nav.open({ name: "settings", section: place, folders: true })}
      />
    </div>
  {/each}

  {#if store !== null && send !== undefined}
    <div class="approval">
      <Approval {store} {send} />
    </div>
  {/if}

  {#if store !== null}
    <div class="notices" style:right="{NOTICES.margin}px" style:--notices-width="{noticesWidth(width, actionPlace)}px">
      <NoticeStack
        notices={store.state.notices}
        {send}
        actions
        update={store.state.update}
        onupdateclosed={(version) => (closedUpdate = version)}
      />
    </div>
  {/if}

  <footer class="text-caption">
    {#if showTelemetry && !minimal}
      <Telemetry tick={hud?.telemetry ?? null} history={hud?.history ?? []} {processor} {lang} />
    {:else}
      <span></span>
    {/if}
    {#if store !== null}
      <div class="entry">
        {#if voiceMode !== null && hud?.settings}
          <!-- Hidden, not unmounted: its held button releases Space's hold when it goes. -->
          <div hidden={!micShown}>
            <Microphone mode={voiceMode} coreMode={mode} voice={hud.voice} send={send ?? coreSend} {hold} />
          </div>
        {/if}
        <!-- Typing waits for the bridge to show what it starts. -->
        <Composer
          {turn}
          speaking={hud?.speaking.value ?? false}
          listening={hud?.listen?.value === "active"}
          send={send ?? coreSend}
          ready={canAnswer(hud?.model ?? null)}
          {draft}
          {attached}
          {minimal}
          onfocuslost={focusHeading}
        />
      </div>
    {:else}
      <span></span>
    {/if}
    <!-- Nothing until the core said whether it answers aloud. -->
    {#if !minimal && hud !== null && hud.voiceOutput !== null}
      <VoiceOutput on={hud.voiceOutput} send={send ?? coreSend} />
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
    left: var(--space-48);
    right: var(--space-48);
    top: 140px;
    bottom: var(--chips-from-bottom);
    overflow: auto;
  }

  /* The chips `chipsFromBottom` above the bottom, so the request's box and the answer's, each of a fixed number
     of lines, never reach the footer. */
  .bottom {
    position: absolute;
    left: max(var(--space-48), calc(50% - 420px));
    right: max(var(--space-48), calc(50% - 420px));
    top: calc(100% - var(--chips-from-bottom));
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-12);
  }

  /* The bar of functions, midway down a side, or across the top between
     the header's corners, its icons on the line of the corner actions. */
  .side {
    position: absolute;
  }

  .side.left,
  .side.right {
    top: 50%;
    transform: translateY(-50%);
  }

  .side.left {
    left: var(--space-24);
  }

  .side.right {
    right: var(--space-24);
  }

  .side.top {
    top: var(--space-16);
    left: 50%;
    transform: translateX(-50%);
  }

  /* The windows' layer: over the core and the bar, under the card and the
     messages, which wait for an answer. */
  .window {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .window > :global(*) {
    pointer-events: auto;
  }

  /* Over the function windows and the popups (`PopupFrame`). */
  .approval {
    z-index: 100;
    position: absolute;
    right: var(--space-32);
    bottom: 140px;
  }

  .notices {
    position: absolute;
    top: 120px;
  }

  /*
   * While a card waits, over it: a notice's buttons stay reachable. Not with a
   * centred popup open, whose close button they would cover.
   */
  :global(body:not(:has(dialog.center))) .approval:not(:empty) ~ .notices {
    z-index: 100;
  }

  footer {
    position: absolute;
    left: var(--space-48);
    right: var(--space-48);
    /* Low enough that the two lines of telemetry stay under the
       longest answer's box. */
    bottom: var(--space-12);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: var(--space-24);
  }

  .entry {
    display: flex;
    align-items: center;
    gap: var(--space-8);
  }
</style>
