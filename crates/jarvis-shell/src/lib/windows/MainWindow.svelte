<script lang="ts">
  // The main window: one of four screens, moved by the user and
  // by the core's `ui.show`; Escape reduces the full screen. Its colors are
  // the theme the core says is in use. The full screen asks, at the
  // first launch, whether Jarvis starts with the computer. The
  // journey opens when the core's `onboarding.state` says so, and only then
  // (ADR-0072).
  import { type Snippet, untrack } from "svelte";
  import { send as coreSend, type Send } from "../bridge/send";
  import { systemClock, type Clock } from "../clock";
  import { leaveFilledField } from "../nav/focus";
  import { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN, type Screen } from "../nav/screen";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import Popups from "../popups/Popups.svelte";
  import { initialState, type HudState } from "../stores/hud";
  import type { HudStore } from "../stores/hud.svelte";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import History from "../screens/History.svelte";
  import Journey from "../screens/Journey.svelte";
  import Settings from "../screens/Settings.svelte";
  import Waiting from "../screens/Waiting.svelte";
  import AutostartQuestion from "../settings/AutostartQuestion.svelte";
  import { drawTheme, ThemeChoice } from "../settings/theme.svelte";
  import { texts } from "../texts";
  import type { WindowSwitch } from "./switch";

  let {
    hud,
    windows,
    screen,
    children,
    store = null,
    send = coreSend,
    clock = systemClock,
  }: {
    /** What the core said, the last `ui.show` included; the store's state when not given. */
    hud?: HudState;
    /** Carries the moves to the reduced window. */
    windows: WindowSwitch;
    /** The screen shown first; the full screen when not given. */
    screen?: Screen;
    /** What the full screen shows between its frame's parts. */
    children?: Snippet;
    /** The core's state; `null` until the bridge feeds one. */
    store?: HudStore | null;
    /** Sends the commands of the screens. */
    send?: Send;
    /** The time the screens read, to tell today from yesterday. */
    clock?: Clock;
  } = $props();

  // Before the bridge feeds a store, the screens show a core that said nothing yet.
  const empty = initialState();
  const state = $derived(hud ?? store?.state ?? empty);

  // The first screen is read once: later moves belong to the navigator.
  const nav = new Navigator(
    untrack(() => windows),
    untrack(() => screen),
  );

  const theme = new ThemeChoice(untrack(() => send));
  void theme.load();

  $effect(() => theme.follow(state.theme));

  drawTheme(() => theme.current);

  // Runs again on a new `ui.show` only: `follow` reads the screen too.
  $effect(() => {
    const shown = state.view;
    untrack(() => void nav.follow(shown));
  });

  // The journey: the core decides whether it is open and on which
  // step; the window follows `onboarding.state` and nothing else. A journey
  // the core ended leaves the screen for the full screen. A HUD that heard no
  // state never opens it, whatever `models.state` says.
  $effect(() => {
    const journey = state.onboarding;
    if (journey === null) return;
    if (journey.open && nav.screen.name !== "onboarding") nav.open({ name: "onboarding" });
    if (!journey.open && nav.screen.name === "onboarding") nav.open(FULLSCREEN);
  });

  function onkeydown(event: KeyboardEvent): void {
    // A key of an input method's composition is the field's, not the window's.
    if (event.defaultPrevented || event.repeat || event.isComposing) return;
    if (nav.screen.name === "settings" && leaveFilledField(event)) {
      event.preventDefault();
      return;
    }
    void nav.key(event.key);
  }
</script>

<svelte:window {onkeydown} />

{#if nav.screen.name === "fullscreen"}
  <Fullscreen {nav} {store} {send} {children} appearance={theme.appearance} />
  <!-- Read again at each return: the settings' switch is an answer too. -->
  <AutostartQuestion {send} />
{:else if nav.screen.name === "settings"}
  <Settings {nav} section={nav.screen.section} plugin={nav.screen.plugin} folders={nav.screen.folders} hud={state} {send} {theme} {clock} />
{:else if nav.screen.name === "history"}
  <History {nav} {send} {clock} />
{:else if state.onboarding !== null}
  <!-- The notices take a band of their own above the journey: they never
       cover a step's buttons. -->
  <div class="journey-window">
    <div class="journey-notices" class:shown={state.notices.length > 0}>
      <NoticeStack notices={state.notices} {send} actions />
    </div>
    <div class="journey-frame">
      <Journey
        journey={state.onboarding}
        install={state.models}
        profile={state.profile}
        level={state.levels.input}
        woke={state.woke}
        settings={state.settings}
        shortcuts={state.shortcuts}
        {send}
        reducedMotion={state.settings?.reducedMotion ?? false}
      />
    </div>
  </div>
{:else}
  <Fullscreen {nav} {store} {send} {children} appearance={theme.appearance} />
{/if}

{#if store !== null && (nav.screen.name === "settings" || nav.screen.name === "history")}
  <Waiting {store} {nav} {send} />
{/if}

<!-- A plugin's popup sits over whatever screen is shown. -->
<Popups
  popups={state.popups}
  clock={store?.clock ?? clock}
  calendar={clock}
  {send}
  reducedMotion={state.settings?.reducedMotion ?? false}
/>

{#if nav.failure !== null}
  <p class="failure" role="alert">{texts.nav.switchFailed}</p>
{/if}

<style>
  /* A heading focused on arrival (`focusOnMount`) is a landmark for the
     screen reader and the start of Tab, not a control: no ring. */
  :global(h1[tabindex="-1"]:focus) {
    outline: none;
  }

  /* Notices during the first-launch journey (e.g. a brought model failing to
     start): in the flow, so the journey gets the height left under them. Past
     two fifths of the window they scroll. */
  .journey-window {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--color-bg);
  }

  .journey-notices {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: flex-end;
    max-height: 40%;
    overflow-y: auto;
  }

  .journey-notices.shown {
    padding: var(--space-12) var(--space-24);
  }

  .journey-frame {
    flex: 1;
    min-height: 0;
  }

  .failure {
    position: fixed;
    left: 50%;
    bottom: var(--space-64);
    transform: translateX(-50%);
    margin: 0;
    padding: var(--space-8) var(--space-12);
    font-size: var(--text-small);
    color: var(--color-danger);
    background: var(--color-surface);
    border: var(--stroke-hairline) solid var(--color-danger-line);
  }
</style>
