<script lang="ts">
  // The HUD's one dialog. A `modal` one makes the rest of the page inert, and
  // stands aside (non-modal) while an approval card waits (`card-waits.ts`);
  // the other leaves the user's work usable. Its owner keeps it mounted and
  // closes it: the dialog only asks, on Escape (`onclose`), so the key never
  // reaches the screen under it. The focus goes to the heading of a modal
  // one, and back where it was when the dialog goes.
  import type { Snippet } from "svelte";
  import type { HTMLDialogAttributes } from "svelte/elements";
  import { focusOnMount } from "../nav/focus";
  import { cardWaits, joinFrames } from "../popups/card-waits";
  import { stopHeldEnter } from "./held";

  let {
    modal = false,
    onclose,
    element = $bindable(),
    class: className,
    children,
    ...rest
  }: Omit<HTMLDialogAttributes, "onclose" | "oncancel" | "open"> & {
    /** Fixed for the dialog's life. */
    modal?: boolean;
    /** Escape: the owner closes it, or refuses to. */
    onclose: () => void;
    element?: HTMLDialogElement;
    children: Snippet;
  } = $props();

  /**
   * Opens the dialog. A modal one takes the focus on its heading, so a screen
   * reader says what opened and Tab starts inside it; a card beside the user's
   * work leaves the focus where it is, so typing goes on. Opened while a card
   * waits, a modal one takes the focus on its heading unless the card holds
   * it. On unmount, a focus still inside the dialog (or lost to the page) goes
   * back where it was before; a focus the user moved elsewhere stays.
   */
  function present(dialog: HTMLDialogElement) {
    let before = document.activeElement;
    let leaving = false;
    let shutting = false;

    function focusHeading() {
      const heading = dialog.querySelector("h2");
      if (heading !== null) focusOnMount(heading);
    }

    function openModal() {
      dialog.showModal();
      focusHeading();
    }

    /** `show` moves the focus into the dialog: it goes back to `held`. */
    function openBeside(held: Element | null) {
      dialog.show();
      if (held instanceof HTMLElement && held !== document.body && held.isConnected) {
        held.focus({ preventScroll: true });
      } else if (document.activeElement instanceof HTMLElement && dialog.contains(document.activeElement)) {
        document.activeElement.blur();
      }
    }

    /** Closes it to reopen it the other way, which `closed` lets pass. */
    function shut() {
      shutting = true;
      dialog.close();
      shutting = false;
    }

    // Heard from `window`: under a modal dialog the focus may fall to `body`.
    // A key from another layer, the card's or the page's, passes.
    function escape(event: KeyboardEvent) {
      // An Escape that cancels an input method's composition is not for us.
      if (event.key !== "Escape" || event.isComposing || !(event.target instanceof Node)) return;
      if (!dialog.contains(event.target) && !(modal && event.target === document.body)) return;
      // Not the screen's, and not the browser's, which would close it at once.
      event.preventDefault();
      event.stopPropagation();
      onclose();
    }

    /** A close asked by other means than the keys: the owner answers it. */
    function cancel(event: Event) {
      event.preventDefault();
      onclose();
    }

    /** The browser may close a modal whatever `cancel` refused: it opens again. */
    function closed() {
      if (leaving || shutting || dialog.open) return;
      if (modal && !cardWaits()) dialog.showModal();
      else dialog.show();
    }

    window.addEventListener("keydown", escape, true);
    dialog.addEventListener("keydown", stopHeldEnter, true);
    dialog.addEventListener("cancel", cancel);
    dialog.addEventListener("close", closed);

    if (modal && !cardWaits()) {
      openModal();
    } else {
      openBeside(before);
      // Opened by the user from the page: Escape must reach it, not the screen.
      if (modal && !before?.closest("[data-approval-card]")) focusHeading();
    }

    const leave = modal
      ? joinFrames({
          standAside() {
            const held = document.activeElement;
            shut();
            openBeside(held);
          },
          comeBack() {
            // `showModal` throws on a dialog out of the page.
            if (!dialog.isConnected) return;
            const held = document.activeElement;
            const elsewhere = held instanceof HTMLElement && held !== document.body ? held : null;
            const inside = elsewhere !== null && dialog.contains(elsewhere) ? elsewhere : null;
            // `before` may be the card that is leaving: where it sent the focus replaces it.
            if (inside === null && elsewhere !== null && before?.closest("[data-approval-card]")) before = elsewhere;
            shut();
            openModal();
            // The user keeps their place inside the dialog.
            inside?.focus({ preventScroll: true });
          },
        })
      : null;

    return {
      destroy() {
        leaving = true;
        leave?.();
        window.removeEventListener("keydown", escape, true);
        const active = document.activeElement;
        const ours = active === null || active === document.body || dialog.contains(active);
        // Closed before its node leaves the page, which would drop the focus.
        if (dialog.open) dialog.close();
        if (ours && before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
      },
    };
  }
</script>

<dialog {...rest} class={["dialog", className]} class:modal bind:this={element} use:present>
  {@render children()}
</dialog>

<style>
  /* `:where` keeps these under the owner's own rules. */
  :where(.dialog) {
    position: fixed;
    box-sizing: border-box;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    color: var(--color-text);
    font-family: var(--font-sans);
    flex-direction: column;
    opacity: var(--popup-opacity, 1);
  }

  /* The browser's `dialog:not([open])` hides it until then. */
  :where(.dialog)[open] {
    display: flex;
  }

  /* Centred and over the HUD's own layers when not modal, under the approval card. */
  :where(.modal) {
    z-index: var(--layer-dialog);
    inset: 0;
    margin: auto;
  }

  /*
   * `::backdrop` inherits the theme's colour and the card's fade from its
   * dialog (Chromium 122+, Safari 17.4+).
   */
  .dialog::backdrop {
    background: var(--color-backdrop);
    opacity: var(--popup-opacity, 1);
  }
</style>
