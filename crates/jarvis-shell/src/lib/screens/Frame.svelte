<script lang="ts">
  // The panel the settings and the history share (mockups `Reglages`,
  // `Historique`): a side navigation ending with « Revenir à Jarvis », and
  // the screen's heading and content. Its entries are `ListItem`s of the
  // class `side-entry`; the history's side is wider, has no title, and its
  // content brings its own heading.
  import type { Snippet } from "svelte";
  import { focusOnMount } from "../nav/focus";
  import { isMenuKey, menuTarget } from "../nav/menu";
  import type { Navigator } from "../nav/navigator.svelte";
  import { texts } from "../texts";
  import ListItem from "../ui/ListItem.svelte";

  let {
    nav,
    label,
    title,
    titleHidden = false,
    showLabel = true,
    column = "nav",
    side,
    children,
  }: {
    nav: Navigator;
    /** The side navigation's accessible name, and its title when `showLabel`. */
    label: string;
    /** The screen's heading; without it, `children` brings its own. */
    title?: string;
    /** Keeps the heading for screen readers only, when the content's own headings show. */
    titleHidden?: boolean;
    /** Shows `label` as the side's title (the settings' mockup); the history has none. */
    showLabel?: boolean;
    /** Which column the side takes: a navigation, or a list of what it holds. */
    column?: "nav" | "list";
    /** The side navigation's entries. */
    side?: Snippet;
    /** The screen's content. */
    children: Snippet;
  } = $props();

  // The arrows move between the menu's entries, « Revenir à Jarvis » included.
  // Another target, such as the history's search field, keeps its keys.
  function onkeydown(event: KeyboardEvent): void {
    if (!isMenuKey(event.key)) return;
    const entries = [...(event.currentTarget as HTMLElement).querySelectorAll("button")];
    const index = entries.indexOf(event.target as HTMLButtonElement);
    if (index === -1) return;
    const target = menuTarget(event.key, index, entries.length);
    if (target === null) return;
    event.preventDefault();
    entries[target].focus();
  }
</script>

<div class="backdrop">
  <div class={["panel", column]}>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (the group reads the keys of its controls) -->
    <nav aria-label={label} {onkeydown}>
      {#if showLabel}<p class="side-title text-body weight-semibold">{label}</p>{/if}
      {@render side?.()}
      <ListItem class="back" onclick={() => void nav.back()}>{texts.nav.back}</ListItem>
    </nav>
    <main>
      {#if title !== undefined}
        <h1 class="text-title" class:visually-hidden={titleHidden} tabindex="-1" use:focusOnMount>{title}</h1>
      {/if}
      {@render children()}
    </main>
  </div>
</div>

<style>
  .backdrop {
    height: 100%;
    display: grid;
    place-items: center;
    background: var(--color-bg);
  }

  .panel {
    --side-width: var(--width-nav);
    width: min(var(--width-page), calc(100% - 2 * var(--edge-x)));
    height: min(var(--height-page), calc(100% - 2 * var(--edge-y)));
    display: grid;
    grid-template-columns: var(--side-width) minmax(0, 1fr);
    /* The row keeps the panel's height: a long section scrolls inside
       \`main\`, rather than growing the row past the panel, which clipped
       it and scrolled the whole panel when a control took the focus. */
    grid-template-rows: minmax(0, 1fr);
    overflow: hidden;
    background: var(--color-surface);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popup);
  }

  .panel.list {
    --side-width: var(--width-list);
  }

  @media (max-width: 1199px) {
    .panel {
      --side-width: var(--width-nav-narrow);
    }

    .panel.list {
      --side-width: var(--width-list-narrow);
    }
  }

  nav {
    display: flex;
    flex-direction: column;
    padding: var(--space-24) var(--space-16) var(--space-16);
    background: var(--color-nav);
    border-right: var(--stroke-hairline) solid var(--color-line-faint);
  }

  main {
    padding: var(--space-32) var(--space-48) var(--space-48);
    overflow: auto;
  }

  @media (max-width: 1199px) {
    main {
      padding: var(--space-24) var(--space-32) var(--space-32);
    }
  }

  @media (max-height: 759px) {
    nav {
      padding-top: var(--space-16);
    }
  }

  /* « Revenir à Jarvis » is a link at the foot, as wide as its words. */
  nav :global(.back) {
    align-self: flex-start;
    width: auto;
    margin-top: auto;
    padding: var(--space-8) var(--space-12);
    color: var(--color-text-muted);
  }

  nav :global(.back:hover) {
    background: transparent;
    color: var(--color-text);
  }

  h1 {
    margin: 0 0 var(--space-16);
  }

  .side-title {
    margin: 0;
    padding: 0 var(--space-12) var(--space-12);
  }
</style>
