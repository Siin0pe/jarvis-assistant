<script lang="ts" module>
  /**
   * Where a popup sits (mockups `Popup*.dc.html`, 1440 × 900):
   * - `center`: a large modal over the HUD (web search:
   *   1200 × 732 at 120, 84); the rest of the page is inert meanwhile. While an
   *   approval card waits it is not modal, and the card is drawn over it.
   * - `orb`: a card above the orb, at the bottom right (look at the screen,
   *   file changed: 48 px from the right, 128 px from the bottom), that
   *   leaves the rest of the screen usable.
   * - `side`: a window at the top right (Office changes: 48 px from
   *   the right and from the top), beside the application it talks about;
   *   not modal either.
   */
  export type PopupPlacement = "center" | "orb" | "side";
</script>

<script lang="ts">
  // The frame of the answer panel: its place, its heading, the close button
  // and the privacy line at the bottom that says where the data went. It is a
  // `ui/Dialog`, modal only at the center. What it holds is a surface
  // component that receives typed data only; the frame never renders HTML from
  // a plugin or the model.
  //
  // The owner keeps it mounted while it opens and closes, and gives it its
  // motion (`motion.ts`), read from the HUD's clock.
  import type { Snippet } from "svelte";
  import { texts } from "../texts";
  import Dialog from "../ui/Dialog.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import WindowHeader from "../ui/WindowHeader.svelte";
  import type { FrameMotion } from "./motion";

  interface Props {
    /** Fixed for the frame's life: a placement belongs to a surface. */
    placement: PopupPlacement;
    /** The card's width in px, for `orb` and `side`; `center` takes the screen's. */
    width?: number;
    /** For `side`: px from the top of the screen, to stack a second card under the first. */
    top?: number;
    /** For `side`: px from the right of the screen, to set a second card beside the first. */
    right?: number;
    /** A short accent line above the heading, naming what speaks (« Vérifié par rendu »). */
    eyebrow?: string;
    /** The heading, which also names the dialog. */
    title: string;
    /** A line under the heading: where, when, what was asked. */
    subtitle?: string;
    /** The subtitle's language, when it is not the HUD's (WCAG 3.1.2). */
    subtitleLang?: string;
    /** What left the computer, said at the bottom; none when nothing did. */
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
    right = 48,
    eyebrow,
    title,
    subtitle,
    subtitleLang,
    privacy,
    motion,
    onclose,
    badge,
    aside,
    children,
  }: Props = $props();
  const split = $derived(placement === "center" && aside !== undefined);
  const id = $props.id();

  const close = $derived({ label: texts.popups.close, onclick: onclose });
</script>

{#snippet privacyLine()}
  {#if privacy}
    <p id="{id}-privacy" class="privacy">{privacy}</p>
  {/if}
{/snippet}

{#snippet heading(cross: typeof close | undefined)}
  <WindowHeader
    {title}
    titleId="{id}-title"
    tone={placement === "center" ? "request" : "section"}
    {eyebrow}
    {subtitle}
    {subtitleLang}
    {badge}
    close={cross}
  />
{/snippet}

<Dialog
  modal={placement === "center"}
  class={["popup", placement, split ? "split" : "frame-window", placement !== "center" && "bracketed"]}
  aria-labelledby="{id}-title"
  aria-describedby={privacy ? `${id}-privacy` : undefined}
  style={[
    `--popup-opacity: ${motion.opacity}`,
    `transform: translateY(${motion.offsetPx}px)`,
    placement === "center" ? "" : `--popup-width: ${width}px`,
    placement === "side" ? `--popup-top: ${top}px; --popup-right: ${right}px` : "",
  ].join("; ")}
  {onclose}
>
  {#if split && aside}
    <section class="main frame-window">
      {@render heading(undefined)}
      <div class="body">
        {@render children()}
      </div>
    </section>
    <section class="aside frame-window" aria-labelledby="{id}-aside">
      <WindowHeader title={aside.title} titleId="{id}-aside" level={3} tone="part" subtitle={aside.subtitle} {close} />
      <div class="body">
        {@render aside.content()}
      </div>
      {@render privacyLine()}
    </section>
  {:else}
    {@render heading(close)}
    <div class="body">
      {@render children()}
    </div>
    {@render privacyLine()}
  {/if}
</Dialog>

<style>
  :global(dialog.popup) {
    border-radius: var(--radius);
    gap: var(--space-12);
  }

  :global(dialog.popup.center) {
    width: min(1200px, calc(100vw - 2 * var(--space-32)));
    height: min(732px, calc(100vh - 2 * var(--space-32)));
  }

  /* The center popup's ground, or its main panel's when it has an aside. */
  :global(dialog.popup.center),
  .main {
    gap: var(--space-24);
    padding: var(--space-32) var(--space-48);
    background: var(--panel-solid);
    box-shadow: var(--shadow-popup);
  }

  /* `PopupWeb`'s panels take the same padding on every side. */
  .main {
    padding: var(--space-32);
  }

  :global(dialog.popup.orb) {
    inset: auto 48px 128px auto;
    width: min(var(--popup-width), calc(100vw - 2 * 48px));
    max-height: calc(100vh - 128px - 48px);
    padding: var(--space-24);
  }

  :global(dialog.popup.side) {
    inset: var(--popup-top) var(--popup-right) auto auto;
    width: min(var(--popup-width), calc(100vw - var(--popup-right) - var(--space-24)));
    max-height: calc(100vh - var(--popup-top) - 48px);
    padding: var(--space-24);
    border-radius: 0;
  }

  /*
   * `PopupWeb`: two panels side by side, 700 and 476 px of 1200 with 24 px
   * between, each on its own ground; the dialog itself draws nothing.
   */
  :global(dialog.popup.center.split) {
    padding: 0;
    background: none;
    box-shadow: none;
  }

  :global(dialog.popup.center.split[open]) {
    display: grid;
    grid-template-columns: minmax(0, 700fr) minmax(0, 476fr);
    gap: var(--space-24);
  }

  .main,
  .aside {
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-radius: var(--radius);
  }

  .aside {
    padding: var(--space-32);
    background: var(--color-surface-raised);
    box-shadow: var(--shadow-popup);
  }

  .aside .body {
    margin-top: var(--space-16);
  }

  .aside .privacy {
    padding-top: var(--space-16);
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

  /* The mockup's narrow windows. */
  @media (max-width: 1199px) {
    :global(dialog.popup.center:not(.split)) {
      padding: var(--space-24) var(--space-32);
    }

    .main,
    .aside {
      padding: var(--space-24);
    }
  }
</style>
