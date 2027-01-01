<script lang="ts">
  // The full screen: the header with the clock, the model's state
  // and the corner actions, the bar of functions on the side the settings
  // say, each icon opening its function's window over the full screen,
  // and the telemetry with the keyboard hints. At the bottom, the request and the
  // answer word by word, the entry with its one
  // button, the microphone. The
  // approval card waits at the bottom right, as near the orb.
  // Behind them, the central core and its panels, fed by
  // the same store in the app as in the demo. Each zone's place comes from
  // `fullscreen/geometry.ts`: the core moves aside for a card, a message or a
  // window. The core's notices
  // pile up in the right column, with their buttons, and a downloaded update's
  // with them; while it waits, the gear leads to « Mises à jour ». At the
  // bottom right, a button cuts Jarvis's voice and restores it.
  // The minimal view (`display.minimalView`, Ctrl+E) keeps the orb, the
  // request and the answer, with what asks for the user: the card, the
  // messages, the model's state, a microphone that is cut, missing or failed.
  // The functions' windows are hidden, never unmounted, and the answer and
  // the draft stay as they are: nothing is lost.
  import { onDestroy, tick, type Snippet, untrack } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import { send as coreSend, type Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import Answer from "../fullscreen/answer/Answer.svelte";
  import Composer from "../fullscreen/answer/Composer.svelte";
  import { canAnswer } from "../fullscreen/answer/entry";
  import Stage from "../fullscreen/Stage.svelte";
  import { coreMode } from "../fullscreen/core/mode";
  import { places as zonePlaces, type WindowState } from "../fullscreen/geometry";
  import { activityRows } from "../fullscreen/panels/activity";
  import { answerLines, lineChars, READING_WIDTH } from "../fullscreen/answer/size";
  import FunctionBar from "../fullscreen/edges/FunctionBar.svelte";
  import Header from "../fullscreen/edges/Header.svelte";
  import Telemetry from "../fullscreen/edges/Telemetry.svelte";
  import VoiceOutput from "../fullscreen/edges/VoiceOutput.svelte";
  import { machineClock } from "../fullscreen/edges/clock";
  import { activeFunction, functionEntries, loadPlugins, unlisted, windowed } from "../fullscreen/edges/functions";
  import { creditUrls } from "../fullscreen/edges/home";
  import Suggestions from "../fullscreen/Suggestions.svelte";
  import { suggestionsFor } from "../fullscreen/suggestions";
  import { isOffline, offlineConnections, offlineLines, offlinePlugins } from "../offline";
  import FunctionWindow from "../function-window/FunctionWindow.svelte";
  import { GAP, inside, type Point, type Size } from "../function-window/place";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import { isRunning } from "../stores/hud";
  import { sized } from "../design/scale";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { readyVersion } from "../notices/update";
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
  import type { HudStore } from "../stores/hud.svelte";
  import { processorName } from "./journey/machine";
  import { stillMotion } from "../still";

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
    if (event.defaultPrevented || voiceMode === "muted" || !startsPushToTalk(event)) return;
    // No space written in the empty field it talks from.
    event.preventDefault();
    if (!event.repeat) hold.press();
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
  const offline = $derived(isOffline(hud));
  const suggestions = $derived(
    permissions === null
      ? []
      : suggestionsFor(
          offline ? offlinePlugins(plugins) : plugins,
          states,
          offline ? offlineConnections(connections) : connections,
          permissions,
          lang,
        ),
  );
  const showSuggestions = $derived(
    store !== null &&
      hud !== null &&
      !minimal &&
      canAnswer(hud.model) &&
      (mode === "rest" || mode === "paused") &&
      suggestions.length > 0,
  );
  // A model given up: the way to another one, unless the turn says how it ended.
  const chooseModel = $derived(
    !minimal &&
      hud?.model?.state === "down" &&
      turn?.status !== "failed" &&
      turn?.status !== "interrupted" &&
      !isRunning(turn),
  );
  // That link and its gap take their room from a long answer.
  let chooseHeight = $state(0);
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
  const homeLines = $derived(offline ? offlineLines(hud?.home ?? [], plugins, connections) : (hud?.home ?? []));
  const hiddenHomeLines = $derived(hud?.settings?.display.hiddenHomeLines ?? []);
  const homeCredits = $derived(creditUrls(plugins));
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
  let height = $state(900);
  let width = $state(1440);
  let root: HTMLDivElement | undefined = $state();
  /**
   * The open windows, in the order they opened. `moved` is the corner the user
   * left one at; `null` keeps it in its place beside the core.
   */
  let windows: { id: PluginId; moved: Point | null; height?: number }[] = $state([]);
  /**
   * The open windows from the back to the front: the last one is on top.
   * Drawn as `z-index`, never by reordering the windows: a frame moved in
   * the page loads its page again.
   */
  let stack: PluginId[] = $state([]);
  // A function turned off takes its window with it.
  const shown = $derived(
    windows.flatMap((w) => {
      const plugin = windowed(plugins, states).find((p) => p.manifest.plugin.id === w.id);
      return plugin === undefined ? [] : [{ ...w, plugin }];
    }),
  );
  const windowState: WindowState = $derived(
    shown.length === 0 || minimal ? "none" : shown.some((w) => w.moved === null) ? "placed" : "moved",
  );
  const card = $derived(send !== undefined && (turn?.permission ?? null) !== null);
  let noticesOpen = $state(false);
  /** The height of the entry with what shows over it. */
  let raised = $state(0);
  let startHeight = $state(0);
  let cornerHeight = $state(0);
  let noticesHeight = $state(0);
  let cardHeight = $state(0);
  const at = $derived(
    zonePlaces({
      width,
      height,
      minimal,
      bar: side,
      card,
      notices: noticesOpen,
      window: windowState,
      activity: activityRows(turn, hud?.settings?.language).rows.length > 0,
      raised,
      startHeight,
      cornerHeight,
      noticesHeight,
      cardHeight,
    }),
  );
  /** A window keeps the height it had when the user first moved it, so it does not jump. */
  function sizeOf({ moved, height: kept }: { moved: Point | null; height?: number }): Size {
    if (moved === null) return at.window.size;
    const { width, height } = at.window.movedSize;
    return { width, height: Math.min(height, kept ?? height) };
  }
  /** The height each window is drawn at: its content's, under the one it may reach. */
  let drawn: Partial<Record<PluginId, number>> = $state({});
  /** What a window takes of the screen, for a move to keep it whole. */
  function boxOf(open: { id: PluginId; moved: Point | null; height?: number }): Size {
    const { width, height } = sizeOf(open);
    return { width, height: drawn[open.id] || height };
  }
  /** Where a window may be moved: the full screen down to the bottom bar. */
  const above = $derived({ width, height: height - at.foot + GAP });
  const atPoint = (open: { id: PluginId; moved: Point | null; height?: number }): Point =>
    open.moved === null ? at.window.at : inside(open.moved, boxOf(open), above);

  /** A narrowed box holds one suggestion: a second row would reach the footer. */
  const offered = $derived(at.talk.width < READING_WIDTH * at.unit ? suggestions.slice(0, 1) : suggestions);

  // A suggestion or a line under the clock holding the focus gives it back to
  // the title as it goes (the row, its place in a narrowed one, or the network):
  // read before it leaves the page, so a focus elsewhere or nowhere stays there.
  $effect.pre(() => {
    void showSuggestions;
    void offered;
    void homeLines;
    const held = document.activeElement;
    if (!held?.closest(".suggestions button, .home-lines") || !root?.contains(held)) return;
    void tick().then(() => {
      if (!held.isConnected) focusHeading();
    });
  });

  // The model's link too, as it goes.
  $effect.pre(() => {
    const link = root?.querySelector(".choose-model");
    if (!chooseModel && link && link === document.activeElement) void tick().then(focusHeading);
  });

  function openAt(id: PluginId): void {
    windows = [...windows, { id, moved: null }];
    stack = [...stack, id];
  }

  /** Opens `id`'s window in its place; closes it when open. */
  function toggle(id: PluginId): void {
    if (windows.some((w) => w.id === id)) {
      close(id);
      return;
    }
    openAt(id);
  }

  /** Opens the window a line under the clock names, when its function has one. */
  function openLine(id: PluginId): void {
    if (!windowed(plugins, states).some((p) => p.manifest.plugin.id === id)) return;
    if (windows.some((w) => w.id === id)) {
      front(id);
      return;
    }
    openAt(id);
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
    windows = windows.map((w) => {
      if (w.id !== id) return w;
      return { id, moved: inside(to, boxOf(w), above), height: sizeOf(w).height };
    });
  }

  function nudge(id: PluginId, by: Point): void {
    const from = windows.find((w) => w.id === id);
    if (from === undefined) return;
    const now = atPoint(from);
    move(id, { x: now.x + by.x, y: now.y + by.y });
  }

  /** The window Escape closes: the one in front, when the windows show. */
  function onescape(event: KeyboardEvent): void {
    // A function turned off keeps its window for later, out of reach.
    const last = stack.filter((id) => shown.some((w) => w.id === id)).at(-1);
    if (event.key !== "Escape" || event.repeat || event.defaultPrevented || event.isComposing || last === undefined) return;
    if (minimal || card) return;
    // Only from where nothing else takes Escape: the page itself, its title
    // and the bar the window opened from.
    const target = event.target as Element;
    if (target !== document.body && target.closest("h1, .side") === null) return;
    event.preventDefault();
    close(last);
  }
  // Shown only when the core says so: a setting not yet known counts as off.
  const showTelemetry = $derived(hud?.settings?.showTelemetry === true);
  // Read once by the core at start; shown as the journey's machine step does.
  const processor = $derived(processorName(hud?.onboarding?.machine?.processor?.name ?? ""));
  const updateReady = $derived(readyVersion(hud?.update ?? null) !== null);
</script>

<svelte:window {onkeydown} onkeyup={onpttkeyup} onblur={hold.release} />
<!-- After the tooltips and dialogs, which take Escape on the window's capture,
     and before the window's own, which reduces the full screen. -->
<svelte:document onkeydown={onescape} />

<div
  class="fullscreen"
  bind:this={root}
  bind:clientHeight={height}
  bind:clientWidth={width}
  style:--talk-from-bottom="{height - at.talk.top}px"
>
  {#if store !== null}
    <!-- First, so the edges below paint over it. -->
    <Stage {store} framed {at} hidePanels={minimal} />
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
    lines={homeLines}
    hidden={hiddenHomeLines}
    credits={homeCredits}
    onopenline={openLine}
    infoWidth={at.info}
    infoInset={at.infoInset}
    bind:cornerHeight
    bind:startHeight
  />

  {#if children !== undefined}
    <div class="content">{@render children()}</div>
  {/if}

  <div class="side {side}" aria-busy={loading} hidden={minimal}>
    <FunctionBar {side} {entries} {active} open={windows.map((w) => w.id)} ontoggle={toggle} />
  </div>

  <div
    class="bottom"
    class:squeezed={at.talk.bottom > at.foot}
    style:left="{at.talk.left}px"
    style:width="{at.talk.width}px"
    style:top="{at.talk.top}px"
    style:bottom="{at.talk.bottom}px"
  >
    {#if store !== null}
      <Answer
        {turn}
        {partial}
        clock={store.clock}
        {reducedMotion}
        lines={answerLines(height)}
        perLine={lineChars(at.unit, at.talk.width)}
        under={height - at.talk.top - at.talk.bottom - (chooseModel ? chooseHeight + sized("--space-8", at.unit) : 0)}
        unit={at.unit}
      />
      {#if chooseModel}
        <div bind:offsetHeight={chooseHeight}>
          <Button
            variant="quiet"
            class="choose-model"
            onclick={() => nav.open({ name: "settings", section: "model" })}>{texts.answer.chooseModel}</Button
          >
        </div>
      {/if}
      {#if showSuggestions}
        <Suggestions suggestions={offered} send={send ?? coreSend} />
      {/if}
    {/if}
  </div>

  {#each shown as open (open.id)}
    <!-- A card that waits is alone beside the core. -->
    <div class="window" style:z-index={stack.indexOf(open.id) + 1} hidden={minimal || card}>
      <FunctionWindow
        plugin={open.plugin}
        at={atPoint(open)}
        size={sizeOf(open)}
        send={send ?? coreSend}
        listen={listen ?? ((listener) => store?.listen(listener) ?? (() => {}))}
        {lang}
        {appearance}
        {page}
        onmove={(to) => move(open.id, to)}
        onnudge={(by) => nudge(open.id, by)}
        onheight={(height) => (drawn[open.id] = height)}
        onclose={() => close(open.id)}
        onfront={() => front(open.id)}
        onopen={(place) => nav.open({ name: "settings", section: place, folders: true })}
      />
    </div>
  {/each}

  {#if store !== null && send !== undefined}
    <!-- Placed by the tokens the other screens share; `geometry.ts` makes room for it. -->
    <div class="approval" bind:offsetHeight={cardHeight}>
      <Approval {store} {send} />
    </div>
  {/if}

  {#if store !== null}
    <div
      class="notices"
      style:right="{at.side}px"
      style:top="{at.notices.top}px"
      style:width="{at.notices.width}px"
      style:max-height="{at.notices.maxHeight}px"
      hidden={!at.notices.shown}
      bind:offsetHeight={noticesHeight}
    >
      <NoticeStack
        notices={store.state.notices}
        {send}
        actions
        update={store.state.update}
        room={at.notices.room}
        onopen={(open) => (noticesOpen = open)}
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
      <div class="entry" style:--entry-width="{at.entryWidth}px">
        <!-- Typing waits for the bridge to show what it starts. -->
        <Composer
          {turn}
          speaking={hud?.speaking.value ?? false}
          listening={hud?.listen?.value === "active"}
          send={send ?? coreSend}
          ready={canAnswer(hud?.model ?? null)}
          mode={voiceMode}
          voice={hud?.voice ?? null}
          {hold}
          {draft}
          {attached}
          {minimal}
          onraised={(value) => (raised = value)}
        />
      </div>
    {:else}
      <span></span>
    {/if}
    <div class="toggles">
      {#if voiceMode !== null && hud?.settings}
        <!-- Hidden, not unmounted: what it says of a refused press stays. -->
        <div hidden={!micShown}>
          <Microphone mode={voiceMode} voice={hud.voice} send={send ?? coreSend} />
        </div>
      {/if}
      <!-- Nothing until the core said whether it answers aloud. -->
      {#if !minimal && hud !== null && hud.voiceOutput !== null}
        <VoiceOutput on={hud.voiceOutput} send={send ?? coreSend} />
      {/if}
    </div>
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

  .content {
    position: absolute;
    left: var(--edge-x);
    right: var(--edge-x);
    top: var(--size-stage-top);
    bottom: var(--talk-from-bottom);
    overflow: auto;
  }

  /* The request and the answer, under the core and as wide as its room. */
  .bottom {
    position: absolute;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-8);
    transition: left var(--duration-enter) var(--ease-out);
  }

  /* Files or a long line take part of the zone: the answer's box gives way
     and scrolls, and nothing is drawn past the zone, under them. */
  .bottom.squeezed {
    overflow: hidden auto;
    scrollbar-width: none;
    /* Room for the focus outlines, which the zone would cut. */
    padding: var(--space-8);
    margin: calc(-1 * var(--space-8));
  }

  /* Nothing follows an answer that may run past the zone, nor a long one,
     which takes the room under it. */
  .bottom:has(:global(.answer.compact)) > :global(.suggestions),
  .bottom.squeezed > :global(.suggestions) {
    display: none;
  }

  .bottom.squeezed > :global(.conversation) {
    min-height: 0;
  }

  .bottom.squeezed :global(.answer-frame) {
    display: flex;
    flex-direction: column;
    flex-shrink: 1;
    /* Two lines stay readable; under that, the zone scrolls. */
    min-height: calc(2 * var(--leading-list) * var(--text-subtitle));
  }

  .bottom.squeezed :global(.answer-frame > .scroll) {
    min-height: 0;
  }

  /* The bar of functions, midway down a side, its icons on the line of the
     corner actions, or across the top between the header's corners. */
  .side {
    --out: calc(var(--edge-x) - (var(--target-min) - var(--icon)) / 2 - var(--space-4));
    position: absolute;
  }

  /* While an icon's tooltip shows, over the windows: it takes the first
     Escape, so it must be seen. */
  .side:has(:global(button:hover)),
  .side:has(:global(button:focus-visible)) {
    z-index: calc(var(--layer-dialog) - 1);
  }

  .side.left,
  .side.right {
    top: 50%;
    transform: translateY(-50%);
  }

  .side.left {
    left: var(--out);
  }

  .side.right {
    right: var(--out);
  }

  .side.top {
    top: var(--space-4);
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

  /* Over the function windows and the answer frame (`PopupFrame`). */
  .approval {
    z-index: var(--layer-approval);
    position: absolute;
    right: var(--column-inset);
    bottom: var(--card-lift);
  }

  @media (max-height: 759px) {
    .approval {
      bottom: var(--card-lift-low);
    }
  }

  .notices {
    position: absolute;
    overflow-y: auto;
  }

  /*
   * While a card waits, over it: a notice's buttons stay reachable. Not with a
   * centred answer panel open, whose close button they would cover.
   */
  :global(body:not(:has(dialog.center))) .approval:not(:empty) ~ .notices {
    z-index: var(--layer-approval);
  }

  footer {
    position: absolute;
    left: var(--edge-x);
    right: var(--edge-x);
    bottom: var(--edge-y);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: end;
    gap: var(--space-16);
    color: var(--color-text-muted);
  }

  /* The icons line up with the margins, their targets reaching past them. */
  .toggles {
    justify-self: end;
    display: flex;
    align-items: center;
    margin: 0 calc((var(--icon) - var(--target-min)) / 2) calc((var(--icon) - var(--target-min)) / 2) 0;
  }

  .entry {
    display: flex;
    justify-content: center;
    align-items: center;
    width: var(--entry-width);
    min-height: var(--target-min);
  }

</style>
