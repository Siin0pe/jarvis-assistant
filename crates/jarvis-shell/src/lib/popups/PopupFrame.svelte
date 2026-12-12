<script lang="ts" module>
  /**
   * Where a popup sits (mockups `Popup*.dc.html`, 1440 × 900):
   * - `center`: a large modal over the HUD (web search, e-mail template:
   *   1200 × 732 at 120, 84); the rest of the page is inert meanwhile.
   * - `orb`: a card above the orb, at the bottom right (look at the screen,
   *   file changed: 48 px from the right, 128 px from the bottom), that
   *   leaves the rest of the screen usable.
   * - `side`: a bracketed card at the top right (Office changes: 56 px from
   *   the right, 48 px from the top), beside the application it talks about;
   *   not modal either.
   */
  export type PopupPlacement = "center" | "orb" | "side";
</script>

<script lang="ts">
  // The frame every plugin popup shares (JAR-160): its place, its heading,
  // the close button and Escape, the keyboard focus, and the privacy line at
  // the bottom that says where the data went. What it holds is a surface
  // component that receives typed data only (JAR-161 to JAR-163); the frame
  // never renders HTML from a plugin or the model.
  //
  // The owner keeps it mounted while it opens and closes, and gives it its
  // motion (`motion.ts`), read from the HUD's clock.
  import type { Snippet } from "svelte";
  import { focusOnMount } from "../nav/focus";
  import { texts } from "../texts";
  import Corners from "../ui/Corners.svelte";
  import type { FrameMotion } from "./motion";

  interface Props {
    /** Fixed for the frame's life: a placement belongs to a surface. */
    placement: PopupPlacement;
    /** The card's width in px, for `orb` and `side`; `center` takes the screen's. */
    width?: number;
    /** For `side`: px from the top of the screen, to stack a second card under the first. */
    top?: number;
    /** For `side`: the brackets on four corners, or two (top left, bottom right). */
    corners?: "four" | "two";
    /** A short accent line above the heading, naming what speaks (« Documents Office »). */
    eyebrow?: string;
    /** The heading, which also names the dialog. */
    title: string;
    /**
     * How the heading reads: a `title` (« Jarvis a modifié jest.config.js »),
     * or the user's `question` the content answers (`PopupEcran`: smaller,
     * muted, so the answer under it leads).
     */
    tone?: "title" | "question";
    /** A line under the heading: where, when, what was asked. */
    subtitle?: string;
    /** What left the computer, said at the bottom (« Seule la recherche est sortie, vers le service de recherche. »); none when nothing did. */
    privacy?: string | null;
    motion: FrameMotion;
    /** The close button or Escape: the owner plays the leave, then unmounts. */
    onclose: () => void;
    /** Drawn before the heading (`PopupWeb`'s small core). */
    badge?: Snippet;
    /**
     * A panel beside the content, at the center only (`PopupWeb`'s
     * « Sources »): it takes its own heading, the close button and the
     * privacy line, as the mockup draws them.
     */
    aside?: { title: string; subtitle?: string; content: Snippet };
    children: Snippet;
  }

  let {
    placement,
    width = 440,
    top = 48,
    corners = "four",
    eyebrow,
    title,
    tone = "title",
    subtitle,
    privacy,
    motion,
    onclose,
    badge,
    aside,
    children,
  }: Props = $props();
  const split = $derived(placement === "center" && aside !== undefined);
  const id = $props.id();

  /**
   * Opens the dialog. A modal one takes the focus on its heading, so a
   * screen reader says what opened and Tab starts inside it; a card beside
   * the user's work leaves the focus where it is, so typing goes on. On
   * unmount, a focus still inside the dialog (or lost to the page) goes
   * back where it was before; a focus the user moved elsewhere stays.
   */
  function present(dialog: HTMLDialogElement, modal: boolean) {
    const before = document.activeElement;
    if (modal) dialog.showModal();
    else dialog.show();
    const heading = dialog.querySelector("h2");
    if (modal && heading !== null) focusOnMount(heading);
    return {
      destroy() {
        const active = document.activeElement;
        const ours = active === null || active === document.body || dialog.contains(active);
        if (dialog.open) dialog.close();
        if (ours && before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
      },
    };
  }

  function onkeydown(event: KeyboardEvent) {
    // An Escape that cancels an input method's composition is not for us.
    if (event.key !== "Escape" || event.isComposing) return;
    // The owner closes it, after its leave: not the browser, at once.
    event.preventDefault();
    onclose();
  }

  function oncancel(event: Event) {
    event.preventDefault();
    onclose();
  }
</script>

{#snippet close()}
  <button type="button" class="close" aria-label={texts.popups.close} onclick={onclose}>
    <span aria-hidden="true">×</span>
  </button>
{/snippet}

{#snippet privacyLine()}
  {#if privacy}
    <p id="{id}-privacy" class="privacy">{privacy}</p>
  {/if}
{/snippet}

{#snippet heading()}
  <div class="heading">
    {#if eyebrow}
      <p class="eyebrow">{eyebrow}</p>
    {/if}
    <div class="title">
      {@render badge?.()}
      <h2 id="{id}-title" class:question={tone === "question"} tabindex="-1">{title}</h2>
    </div>
    {#if subtitle}
      <p class="subtitle">{subtitle}</p>
    {/if}
  </div>
{/snippet}

<dialog
  class="popup {placement}"
  class:split
  aria-labelledby="{id}-title"
  aria-describedby={privacy ? `${id}-privacy` : undefined}
  style:--popup-opacity={motion.opacity}
  style:--popup-width={placement === "center" ? undefined : `${width}px`}
  style:--popup-top={placement === "side" ? `${top}px` : undefined}
  style:transform="translateY({motion.offsetPx}px)"
  use:present={placement === "center"}
  {onkeydown}
  {oncancel}
>
  {#if split && aside}
    <section class="main">
      <header>{@render heading()}</header>
      <div class="body">
        {@render children()}
      </div>
    </section>
    <section class="aside" aria-labelledby="{id}-aside">
      <header class="aside-head">
        <h3 id="{id}-aside" class="text-heading">{aside.title}</h3>
        {@render close()}
      </header>
      {#if aside.subtitle}
        <p class="subtitle">{aside.subtitle}</p>
      {/if}
      <div class="body">
        {@render aside.content()}
      </div>
      {@render privacyLine()}
    </section>
  {:else}
    {#if placement === "side"}
      <Corners count={corners} />
    {/if}
    <header>
      {@render heading()}
      {@render close()}
    </header>
    <div class="body">
      {@render children()}
    </div>
    {@render privacyLine()}
  {/if}
</dialog>

<style>
  .popup {
    position: fixed;
    box-sizing: border-box;
    max-width: none;
    max-height: none;
    margin: 0;
    border: 0;
    border-radius: var(--radius);
    color: var(--color-text);
    font-family: var(--font-sans);
    flex-direction: column;
    gap: var(--space-14);
    opacity: var(--popup-opacity, 1);
  }

  /* The browser's `dialog:not([open])` hides it until then. */
  .popup[open] {
    display: flex;
  }

  .popup::backdrop {
    /*
     * A modal (center) popup dims the HUD behind it, as `PopupEcran` dims
     * what lies outside its selection. It fades with the card where
     * `::backdrop` inherits from its dialog (Chromium 122+); elsewhere it
     * shows and goes at once.
     */
    background: rgb(0 0 0 / 0.32);
    opacity: var(--popup-opacity, 1);
  }

  .center {
    inset: 0;
    width: min(1200px, calc(100vw - 2 * var(--space-40)));
    height: min(732px, calc(100vh - 2 * var(--space-40)));
    margin: auto;
  }

  /* The center popup's ground, or its main panel's when it has an aside. */
  .center,
  .main {
    gap: var(--space-28);
    padding: var(--space-36) var(--space-44);
    background: var(--color-surface);
    box-shadow: var(--shadow-popup);
  }

  .orb {
    inset: auto 48px 128px auto;
    width: min(var(--popup-width), calc(100vw - 2 * 48px));
    max-height: calc(100vh - 128px - 48px);
    padding: var(--space-24);
    background: var(--color-surface);
    box-shadow: var(--shadow-card);
  }

  .side {
    inset: var(--popup-top) 56px auto auto;
    width: min(var(--popup-width), calc(100vw - 2 * 56px));
    max-height: calc(100vh - var(--popup-top) - 48px);
    padding: 22px var(--space-24);
    border-radius: 0;
    background: var(--color-scrim);
  }

  /*
   * `PopupWeb`: two panels side by side, 700 and 476 px of 1200 with 24 px
   * between, each on its own ground; the dialog itself draws nothing.
   */
  .center.split {
    padding: 0;
    background: none;
    box-shadow: none;
  }

  .center.split[open] {
    display: grid;
    grid-template-columns: minmax(0, 700fr) minmax(0, 476fr);
    gap: var(--space-24);
  }

  .main,
  .aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-radius: var(--radius);
  }

  .aside {
    padding: var(--space-28) 30px;
    background: var(--color-surface-raised);
    box-shadow: var(--shadow-popup);
  }

  /* `PopupWeb`'s « Jarvis a trouvé quatre sources », beside its small core. */
  .main h2 {
    font-size: var(--text-section);
  }

  .aside h3 {
    margin: 0;
  }

  .aside-head {
    align-items: center;
  }

  .aside .subtitle {
    margin-top: var(--space-6);
  }

  .aside .body {
    margin-top: var(--space-18);
  }

  .aside .privacy {
    padding-top: var(--space-18);
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-16);
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-16);
  }

  h2 {
    margin: 0;
    font-size: var(--text-subtitle);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    line-height: var(--leading-title);
  }

  /* `PopupEcran`'s « Qu'est-ce qui cloche sur ce graphique ? ». */
  h2.question {
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
    letter-spacing: normal;
    line-height: var(--leading-body);
    color: var(--color-text-muted);
  }

  /* Focused by the frame to announce it, not to be acted on: no ring. */
  h2:focus {
    outline: none;
  }

  /* The Office cards' « Documents Office »: condensed, in the accent. */
  .eyebrow {
    margin: 0 0 var(--space-6);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-accent);
  }

  .subtitle {
    margin: var(--space-4) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  /* `PopupWeb`'s « Fermer les sources »: 44 px, on the darkest ground. */
  .close {
    flex: none;
    width: var(--target-min);
    height: var(--target-min);
    padding: 0;
    border: 0;
    border-radius: var(--radius);
    background: var(--color-bg-glow-mid);
    color: var(--color-text);
    font: var(--weight-medium) var(--text-heading) var(--font-sans);
    cursor: pointer;
  }

  .close:hover {
    background: var(--color-accent-fill);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  .privacy {
    margin: auto 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-body);
    color: var(--color-text-muted);
  }
</style>
