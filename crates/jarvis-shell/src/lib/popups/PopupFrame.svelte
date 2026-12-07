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
  import { texts } from "../texts";
  import type { FrameMotion } from "./motion";

  interface Props {
    placement: PopupPlacement;
    /** The card's width in px, for `orb` and `side`; `center` takes the screen's. */
    width?: number;
    /** The heading, which also names the dialog. */
    title: string;
    /** A line under the heading: where, when, what was asked. */
    subtitle?: string;
    /** Where the data went, said at the bottom (« Image analysée sur cet ordinateur, non enregistrée. »). */
    privacy?: string;
    motion: FrameMotion;
    /** The close button or Escape: the owner plays the leave, then unmounts. */
    onclose: () => void;
    children: Snippet;
  }

  let { placement, width = 440, title, subtitle, privacy, motion, onclose, children }: Props = $props();
  const id = $props.id();

  /**
   * Opens the dialog, modal or not, and moves the focus to its heading, so
   * a screen reader says what opened and Tab starts inside it. On unmount,
   * the focus goes back where it was before.
   */
  function present(dialog: HTMLDialogElement, modal: boolean) {
    const before = document.activeElement;
    if (modal) dialog.showModal();
    else dialog.show();
    dialog.querySelector<HTMLElement>("h2")?.focus({ preventScroll: true });
    return {
      destroy() {
        if (dialog.open) dialog.close();
        if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
      },
    };
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    // The owner closes it, after its leave: not the browser, at once.
    event.preventDefault();
    onclose();
  }

  function oncancel(event: Event) {
    event.preventDefault();
    onclose();
  }

  const style = $derived(
    [
      `--popup-opacity: ${motion.opacity}`,
      `transform: translateY(${motion.offsetPx}px)`,
      placement === "center" ? "" : `--popup-width: ${width}px`,
    ]
      .filter(Boolean)
      .join("; "),
  );
</script>

<dialog
  class="popup {placement}"
  aria-labelledby="{id}-title"
  aria-describedby={privacy ? `${id}-privacy` : undefined}
  {style}
  use:present={placement === "center"}
  {onkeydown}
  {oncancel}
>
  {#if placement === "side"}
    <span class="corner tl" aria-hidden="true"></span>
    <span class="corner tr" aria-hidden="true"></span>
    <span class="corner bl" aria-hidden="true"></span>
    <span class="corner br" aria-hidden="true"></span>
  {/if}
  <header>
    <div class="heading">
      <h2 id="{id}-title" tabindex="-1">{title}</h2>
      {#if subtitle}
        <p class="subtitle">{subtitle}</p>
      {/if}
    </div>
    <button type="button" class="close" aria-label={texts.popups.close} onclick={onclose}>
      <span aria-hidden="true">×</span>
    </button>
  </header>
  <div class="body">
    {@render children()}
  </div>
  {#if privacy}
    <p id="{id}-privacy" class="privacy">{privacy}</p>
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
    opacity: var(--popup-opacity, 1);
  }

  .popup[open] {
    display: flex;
    flex-direction: column;
    gap: var(--space-14);
  }

  .popup::backdrop {
    /* `PopupEcran`'s dimming of what lies outside the selection. */
    background: rgb(0 0 0 / 0.32);
    opacity: var(--popup-opacity, 1);
  }

  .center {
    inset: 0;
    width: min(1200px, calc(100vw - 2 * var(--space-40)));
    height: min(732px, calc(100vh - 2 * var(--space-40)));
    margin: auto;
    padding: var(--space-36) var(--space-44);
    gap: var(--space-28);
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
    inset: 48px 56px auto auto;
    width: min(var(--popup-width), calc(100vw - 2 * 56px));
    max-height: calc(100vh - 2 * 48px);
    padding: 22px var(--space-24);
    border-radius: 0;
    background: var(--color-scrim);
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-16);
  }

  h2 {
    margin: 0;
    font-size: var(--text-subtitle);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-title);
    line-height: var(--leading-title);
  }

  /* Focused by the frame to announce it, not to be acted on: no ring. */
  h2:focus {
    outline: none;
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

  .corner {
    position: absolute;
    width: var(--bracket-size);
    height: var(--bracket-size);
    border: 0 solid var(--color-accent);
    pointer-events: none;
  }

  .tl {
    inset: 0 auto auto 0;
    border-width: var(--stroke-hairline) 0 0 var(--stroke-hairline);
  }

  .tr {
    inset: 0 0 auto auto;
    border-width: var(--stroke-hairline) var(--stroke-hairline) 0 0;
  }

  .bl {
    inset: auto auto 0 0;
    border-width: 0 0 var(--stroke-hairline) var(--stroke-hairline);
  }

  .br {
    inset: auto 0 0 auto;
    border-width: 0 var(--stroke-hairline) var(--stroke-hairline) 0;
  }
</style>
