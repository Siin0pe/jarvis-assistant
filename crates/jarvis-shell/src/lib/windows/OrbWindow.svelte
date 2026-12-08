<script lang="ts">
  // The reduced window (JAR-136): borderless and transparent, it holds the
  // orb; a click on it brings the full screen back. The orb's six states
  // come with JAR-146 and the approval card with JAR-147. By the orb, the
  // status bubble and the core's notices (JAR-148); the window grows to hold
  // them, then shrinks back to the orb (`fit.ts`).
  //
  // A right click on the orb, the Menu key or Shift+F10 opens its menu
  // (JAR-188): an HTML menu in this window, for the tray icon's actions
  // (ADR-0051). Every item asks the core through `send`, or ends Jarvis as
  // the tray's « Quitter » does (`windows/quit.ts`); the menu decides
  // nothing (`reduced/orb_menu.ts`). The focus comes back to the orb when
  // the menu closes.
  import { tick } from "svelte";
  import Approval from "../approval/Approval.svelte";
  import type { Send } from "../bridge/send";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import Orb from "../orb/Orb.svelte";
  import { bubbleOf } from "../reduced/bubble";
  import OrbMenu from "../reduced/OrbMenu.svelte";
  import { choose, type OrbMenuItem } from "../reduced/orb_menu";
  import StatusBubble from "../reduced/StatusBubble.svelte";
  import type { HudStore } from "../stores/hud.svelte";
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
  }: {
    /** Brings the main window back. */
    onopen: () => void;
    /** The core's state; `null` until the bridge feeds one (JAR-137). */
    store?: HudStore | null;
    /** Sends the commands of what is shown by the orb (`notice.dismiss`). */
    send?: Send;
    /** Sizes the window to what it holds; none in a demo, which draws it. */
    fit?: WindowFit;
    /** `false` while the window is hidden: the orb stops drawing (§6.5). */
    visible?: boolean;
    /** Ends Jarvis, as the tray icon's « Quitter » does; a fake in tests. */
    quit?: Quit;
  } = $props();

  // The orb inside the button's hairline border.
  const ORB_SIZE = 78;

  const bubble = $derived(store === null ? null : bubbleOf(store.state));
  /** The listening state the menu's listening item follows. */
  const listen = $derived(store?.state.listen?.value ?? null);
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
    const choice = choose(item, listen);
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
      if (outcome.status === "rejected") menuError = texts.orb.menu.refused(outcome.error.code);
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
<svelte:window {onpointerdown} onblur={() => void closeMenu()} />

<div class="orb-window">
  <!-- Never the webview's own context menu, on the menu either. -->
  <div class="content" role="presentation" bind:this={content} oncontextmenu={(event) => event.preventDefault()}>
    {#if store !== null && send !== undefined}
      <Approval {store} {send} />
    {/if}
    {#if store !== null}
      <NoticeStack notices={store.state.notices} {send} />
    {/if}
    {#if send !== undefined && menuOpen}
      <div class="menu-root" bind:this={menuRoot}>
        <OrbMenu {listen} onchoose={(item) => void chooseItem(item)} onclose={() => void closeMenu()} />
      </div>
    {/if}
    {#if menuError !== null}
      <p class="menu-error" role="alert">{menuError}</p>
    {/if}
    <div class="row">
      <StatusBubble {bubble} />
      <button
        type="button"
        class="orb"
        bind:this={orbButton}
        aria-label={texts.nav.openFullscreen}
        aria-haspopup={send === undefined ? undefined : "menu"}
        aria-expanded={send === undefined ? undefined : menuOpen}
        onclick={openFullscreen}
        {oncontextmenu}
        onkeydown={onOrbKeydown}
      >
        {#if store !== null}
          <!-- The six states, drawn from the core's events (JAR-146, JAR-182). -->
          <Orb {store} size={ORB_SIZE} {visible} />
        {:else}
          <span class="core" aria-hidden="true"></span>
        {/if}
      </button>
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
    box-sizing: border-box;
    height: 100%;
    position: relative;
    overflow: hidden;
  }

  /* Anchored at the bottom right, 8 px in (`ORB_WINDOW_MARGIN`), at its own
     size whatever the window's: the window is sized from it. */
  .content {
    position: absolute;
    right: var(--space-8);
    bottom: var(--space-8);
    width: max-content;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-12);
  }

  /* Mockup 02: the bubble 12 px left of the orb, centred on it. */
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }

  .menu-root {
    align-self: flex-end;
  }

  /* An item the core refused: above the orb, where the menu was. */
  .menu-error {
    margin: 0;
    padding: var(--space-10) var(--space-16);
    font-size: var(--text-small);
    color: var(--color-danger);
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid var(--color-danger-line);
  }

  .orb {
    flex: none;
    width: 80px;
    height: 80px;
    padding: 0;
    display: grid;
    place-items: center;
    border-radius: 50%;
    border: var(--stroke-hairline) solid var(--color-line);
    background: radial-gradient(circle, var(--color-surface-raised), var(--color-bg) 70%);
    cursor: pointer;
  }

  .orb:hover {
    border-color: var(--color-accent);
  }

  .orb:focus-visible {
    outline-offset: 0;
  }

  .core {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--color-accent);
    opacity: 0.6;
  }
</style>
