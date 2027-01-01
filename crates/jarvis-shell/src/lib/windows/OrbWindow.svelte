<script lang="ts">
  // The reduced window: borderless and transparent, it holds the
  // orb; a click on it brings the full screen back. Left of the orb, a pill
  // writes its state, none at rest. Above it, the core's notices, the reply
  // and the approval card; the window grows to hold them, then shrinks back
  // to the orb (`fit.ts`). What is too tall for the screen scrolls.
  //
  // A right click on the orb, the Menu key or Shift+F10 opens its menu:
  // an HTML menu in this window, for the tray icon's actions and Jarvis's
  // voice, cut or restored. Every item asks the core through `send`, or ends Jarvis as
  // the tray's « Quitter » does (`windows/quit.ts`); the menu decides
  // nothing (`reduced/orb_menu.ts`). The focus comes back to the orb when
  // the menu closes.
  import { tick } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import type { Send } from "../bridge/send";
  import { coreCenter } from "../fullscreen/core/mode";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import Orb from "../orb/Orb.svelte";
  import { deafness, orbState } from "../orb/state";
  import OrbButton from "../ui/OrbButton.svelte";
  import OrbMenu from "../reduced/OrbMenu.svelte";
  import Reply from "../reduced/Reply.svelte";
  import { choose, type OrbMenuItem, type OrbMenuState } from "../reduced/orb_menu";
  import { drawTheme } from "../settings/theme.svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import Message from "../ui/Message.svelte";
  import { texts } from "../texts";
  import { quit as endJarvis, type Quit } from "./quit";
  import { windowSizeFor, type WindowFit } from "./fit";

  let {
    onopen,
    store = null,
    send,
    fit,
    visible = true,
    quit = endJarvis,
    feedFailed = false,
  }: {
    /** Brings the main window back. */
    onopen: () => void;
    /** The core's state; `null` until the bridge feeds one. */
    store?: HudStore | null;
    /** Sends the commands of what is shown by the orb (`notice.dismiss`). */
    send?: Send;
    /** Sizes the window to what it holds; none in a demo, which draws it. */
    fit?: WindowFit;
    /** `false` while the window is hidden: the orb stops drawing (§6.5). */
    visible?: boolean;
    /** Ends Jarvis, as the tray icon's « Quitter » does; a fake in tests. */
    quit?: Quit;
    /** Whether the core's event feed is broken: the orb says so too. */
    feedFailed?: boolean;
  } = $props();

  // From the store alone: this window may not send `status` (`may_send`).
  drawTheme(() => store?.state.theme ?? null);

  // The orb inside the button's hairline border, 78 px in all.
  const ORB_SIZE = 76;

  const mode = $derived(store === null ? "rest" : orbState(store.state));

  /** The state the menu's listening, stop and voice items follow. */
  const core = $derived<OrbMenuState>({
    listen: store?.state.listen?.value ?? null,
    voiceOutput: store?.state.voiceOutput ?? null,
    // Speech outlasts the state drawn: a card's question is read while the orb
    // waits. Thinking with the voice off, there is no speech to stop.
    busy: store?.state.speaking.value === true || (mode === "thinking" && store?.state.voiceOutput !== false),
  });

  /** The state in the central core's words; none at rest, Jarvis hearing its name. */
  const pill = $derived.by(() => {
    if (store === null) return null;
    const quiet = mode === "rest" && deafness(store.state) === null && (store.state.voiceMode ?? "listen") === "listen";
    return quiet ? null : coreCenter(store.state, mode).title;
  });
  /** The screen's height, read again at each resize: the orb may change screens. */
  let room = $state(window.screen.availHeight);

  let content: HTMLElement | undefined = $state();
  let orbButton: HTMLButtonElement | undefined = $state();
  let menuRoot: HTMLElement | undefined = $state();
  let menuOpen = $state(false);
  /** Why the core did not take an item, shown once the menu has closed. */
  let menuError: string | null = $state(null);

  $effect(() => {
    const element = content;
    const window = fit;
    if (element === undefined || window === undefined) return;
    const observer = new ResizeObserver(([entry]) => {
      const [box] = entry.borderBoxSize;
      window.fit(windowSizeFor(box.inlineSize, box.blockSize)).catch((e: unknown) => {
        console.error("the reduced window could not be resized", e);
      });
    });
    observer.observe(element);
    return () => observer.disconnect();
  });

  /** Opens the menu, as a right click or the keyboard asks. */
  function openMenu(): void {
    if (send === undefined || menuOpen) return;
    menuError = null;
    menuOpen = true;
  }

  /** Closes the menu and gives the focus back to the orb. */
  async function closeMenu(): Promise<void> {
    if (!menuOpen) return;
    menuOpen = false;
    await tick();
    // A menu reopened meanwhile (a second right click) keeps its focus.
    if (!menuOpen) orbButton?.focus();
  }

  /** Runs `item` once the menu is closed, whatever its answer. */
  async function chooseItem(item: OrbMenuItem): Promise<void> {
    // Read now, with the words the user chose: the state may change while
    // the menu closes.
    const choice = choose(item, core);
    await closeMenu();
    if (send === undefined) return;
    if (choice.kind === "quit") {
      try {
        await quit();
      } catch (e: unknown) {
        console.error("Jarvis could not be quit from the orb", e);
        menuError = texts.orb.menu.unsent;
      }
      return;
    }
    try {
      const outcome = await send(choice.command);
      if (outcome.status === "rejected") {
        menuError = outcome.error.code === "microphone_closed" ? texts.orb.menu.closed : texts.orb.menu.refused;
      }
    } catch (e: unknown) {
      console.error(`${choice.command.type} did not reach the core`, e);
      menuError = texts.orb.menu.unsent;
    }
  }

  /** A click on the orb opens the full screen, unless the menu is open. */
  function openFullscreen(): void {
    if (menuOpen) {
      void closeMenu();
      return;
    }
    onopen();
  }

  function oncontextmenu(event: MouseEvent): void {
    // Never the webview's own context menu.
    event.preventDefault();
    openMenu();
  }

  function onOrbKeydown(event: KeyboardEvent): void {
    const menuKey = event.key === "ContextMenu" || event.key === "Apps";
    const shiftF10 = event.key === "F10" && event.shiftKey;
    if (!menuKey && !shiftF10) return;
    event.preventDefault();
    openMenu();
  }

  /**
   * A press outside the menu closes it, as a context menu does; any press
   * takes away the last item's refusal.
   */
  function onpointerdown(event: PointerEvent): void {
    menuError = null;
    if (!menuOpen) return;
    const target = event.target as Node | null;
    if (target !== null && (menuRoot?.contains(target) === true || orbButton?.contains(target) === true)) {
      return;
    }
    void closeMenu();
  }
</script>

<!-- A press on the desktop or another application never reaches this page:
     the window losing the focus closes the menu too. -->
<svelte:window {onpointerdown} onblur={() => void closeMenu()} onresize={() => (room = window.screen.availHeight)} />

<div class="orb-window">
  <!-- Never the webview's own context menu, on the menu either. -->
  <div
    class="content"
    role="presentation"
    style:--room="{room}px"
    bind:this={content}
    oncontextmenu={(event) => event.preventDefault()}
  >
    <div class="above">
      {#if store !== null}
        <div class="column">
          <NoticeStack notices={store.state.notices} {send} />
        </div>
        <Reply {store} {visible} onclose={() => orbButton?.focus()} />
      {/if}
      {#if store !== null && send !== undefined}
        <Approval {store} {send} />
      {/if}
      {#if send !== undefined && menuOpen}
        <div class="menu-root" bind:this={menuRoot}>
          <OrbMenu {core} onchoose={(item) => void chooseItem(item)} onclose={() => void closeMenu()} />
        </div>
      {/if}
      {#if menuError !== null}
        <Message tone="error" class="menu-error frame-line" role="alert">{menuError}</Message>
      {/if}
      {#if feedFailed}
        <Message tone="error" class="feed-error frame-line" role="alert">{texts.bridge.feedFailed}</Message>
      {/if}
    </div>
    <div class="bottom">
      {#if pill !== null}
        <!-- The orb's own status region reads the state aloud. -->
        <p class="pill frame-line text-body" aria-hidden="true">{pill}</p>
      {/if}
      <OrbButton
        bind:ref={orbButton}
        aria-label={texts.nav.openFullscreen}
        aria-haspopup={send === undefined ? undefined : "menu"}
        aria-expanded={send === undefined ? undefined : menuOpen}
        onclick={openFullscreen}
        {oncontextmenu}
        onkeydown={onOrbKeydown}
      >
        {#if store !== null}
          <!-- The six states, drawn from the core's events. -->
          <Orb {store} size={ORB_SIZE} {visible} />
        {:else}
          <span class="core" aria-hidden="true"></span>
        {/if}
      </OrbButton>
    </div>
  </div>
</div>

<style>
  /* The window is transparent (`tauri.conf.json`): so is the page. */
  :global(:root:has(.orb-window)),
  :global(body:has(.orb-window)) {
    background: transparent;
  }

  /* The orb at the bottom right, 8 px in from the 96 px window's edges
     (centered in it); the card above it, as on mockup 02. */
  .orb-window {
    /* The mockup's widths on a small screen, without the full screen's floors. */
    --width-card: var(--width-card-unit);
    --width-notice: var(--width-notice-unit);
    box-sizing: border-box;
    height: 100%;
    position: relative;
    overflow: hidden;
  }

  /* Anchored at the bottom right, 8 px in (`ORB_WINDOW_MARGIN`), at its own
     size whatever the window's: the window is sized from it. No taller than
     the screen less the orb's distance to its edge. */
  .content {
    position: absolute;
    right: var(--space-8);
    bottom: var(--space-8);
    width: max-content;
    max-height: calc(var(--room) - var(--space-48) - var(--space-16));
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  /* What shows above the orb, the mockup's 20 px above it. The messages and
     the reply give way when the screen is too low, and the menu over a card;
     the card never does. */
  .above {
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-8);
    margin-bottom: calc(var(--space-12) + var(--space-8));
  }

  .above > :global(*) {
    flex: none;
  }

  .column {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  .above > :global(.column),
  .above > :global(.reply) {
    flex: 0 1 auto;
    min-height: 0;
  }

  .column {
    overflow-y: auto;
  }

  /* Over a card on a low screen, the menu scrolls: the card stays whole and
     the orb uncovered. */
  .above:has(:global([data-approval-card])) > .menu-root {
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
  }

  /* With nothing to show, the column leaves the flow without leaving the
     accessibility tree, so a first notice is still announced. */
  .above:not(:has(:global(p), :global(button))) {
    position: absolute;
    pointer-events: none;
  }

  /* As on the mockup: messages alone sit one gap higher, the menu one lower. */
  .above:has(:global(.notice)):not(:has(:global(.reply), :global([data-approval-card]), .menu-root)) {
    margin-bottom: calc(var(--space-12) + var(--space-16));
  }

  .above:has(> .menu-root) {
    margin-bottom: var(--space-12);
  }

  /* The window is transparent: the count needs a face to be read on any
     desktop. */
  .column > :global(.notices > .more) {
    padding: 0 var(--space-4);
    background: var(--panel-solid);
  }

  .bottom {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }

  .pill {
    margin: 0;
    padding: var(--space-8) var(--space-16);
    white-space: nowrap;
    color: var(--color-text);
  }

  /* An item the core refused: above the orb, where the menu was. */
  :global(.menu-error.frame-line) {
    margin: 0;
    padding: var(--space-8) var(--space-16);
    border-color: var(--color-danger-line);
  }

  :global(.feed-error.frame-line) {
    max-width: var(--width-notice);
    margin: 0;
    padding: var(--space-8) var(--space-16);
    border-color: var(--color-danger-line);
  }

  .core {
    width: var(--size-orb-core);
    height: var(--size-orb-core);
    border-radius: 50%;
    background: var(--color-accent);
    opacity: var(--opacity-core);
  }
</style>
