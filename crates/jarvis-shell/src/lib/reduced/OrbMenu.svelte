<script lang="ts">
  // The orb's right-click menu: an HTML menu in the orb's window,
  // not a native `Menu::popup` (ADR-0051). It takes the focus when it opens,
  // the arrows, Home and End move between its items, Enter chooses, Escape
  // or Tab closes it and gives the focus back to the orb (`OrbWindow`).
  // Every item asks the core, or ends Jarvis as the tray icon does; this
  // component decides nothing (`reduced/orb_menu.ts`).
  import { onMount } from "svelte";
  import { texts } from "../texts";
  import { ORB_MENU_ITEMS, type OrbMenuItem, type OrbMenuState } from "./orb_menu";

  let {
    core,
    onchoose,
    onclose,
  }: {
    /** What the listening and voice items' words follow. */
    core: OrbMenuState;
    /** Runs the item chosen; the owner closes the menu. */
    onchoose: (item: OrbMenuItem) => void;
    /** Closes the menu and gives the focus back to the orb. */
    onclose: () => void;
  } = $props();

  let menu: HTMLElement | undefined = $state();

  /** The items, in the order shown. */
  function items(): HTMLButtonElement[] {
    return [...(menu?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];
  }

  // A context menu opens on its first item, as the ARIA APG says.
  onMount(() => items()[0]?.focus());

  function onkeydown(event: KeyboardEvent): void {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const focus = (index: number) => all[(index + all.length) % all.length]?.focus();
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        focus(at + 1);
        break;
      case "ArrowUp":
        event.preventDefault();
        focus(at < 0 ? all.length - 1 : at - 1);
        break;
      case "Home":
        event.preventDefault();
        focus(0);
        break;
      case "End":
        event.preventDefault();
        focus(all.length - 1);
        break;
      case "Enter":
        // A button activates on Enter in a browser; the menu does it itself
        // so that the choice is the one the test can make (happy-dom has no
        // default action), and the key is not taken twice.
        event.preventDefault();
        all[at]?.click();
        break;
      case "Escape":
      case "Tab":
        event.preventDefault();
        onclose();
        break;
    }
  }

  /** The words of `item`, the listening and voice items' by the state. */
  function label(item: OrbMenuItem): string {
    const words = texts.orb.menu;
    switch (item) {
      case "open":
        return words.open;
      case "listen":
        return core.listen === "active" ? words.pause : core.listen === "paused" ? words.resume : words.listen;
      case "stop":
        return words.stop;
      case "voice":
        return core.voiceOutput === false ? texts.voiceOutput.restore : texts.voiceOutput.cut;
      case "settings":
        return words.settings;
      case "quit":
        return words.quit;
    }
  }
</script>

<div
  class="menu"
  role="menu"
  aria-label={texts.orb.menu.label}
  aria-orientation="vertical"
  tabindex="-1"
  bind:this={menu}
  {onkeydown}
>
  {#each ORB_MENU_ITEMS as item (item)}
    <button type="button" role="menuitem" tabindex="-1" onclick={() => onchoose(item)}>
      {label(item)}
    </button>
  {/each}
</div>

<style>
  /* Dark glass (mockup 02), above the orb; the window grows to
     hold it (`fit.ts`) and shrinks back when it closes. */
  .menu {
    box-sizing: border-box;
    min-width: 210px;
    display: flex;
    flex-direction: column;
    padding: var(--space-6) 0;
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid rgb(var(--color-accent-rgb) / 0.2);
    box-shadow: var(--shadow-window);
    animation: up var(--duration-enter) var(--ease-out) both;
  }

  .menu button {
    display: block;
    width: 100%;
    min-height: var(--target-compact);
    padding: var(--space-8) var(--space-16);
    border: 0;
    background: none;
    text-align: left;
    font: inherit;
    font-size: var(--text-small);
    color: var(--color-text);
    cursor: pointer;
  }

  .menu button:hover {
    background: var(--color-accent-fill);
    color: var(--color-accent);
  }

  /* The ring is the global `:focus-visible` (`base.css`); the item also
     takes the hover ground, which does not move the focus. */
  .menu button:focus-visible {
    background: var(--color-accent-fill);
    color: var(--color-accent);
  }

  @keyframes up {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .menu {
      animation: none;
    }
  }
</style>
