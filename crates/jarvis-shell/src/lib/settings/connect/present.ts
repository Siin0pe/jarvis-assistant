// The window as a modal dialog: its keys, and the focus given back when it goes.
import { stopHeldEnter } from "../../ui/held";

export function presentModal(node: HTMLDialogElement, onremove: () => void) {
  const previous = document.activeElement;
  // Escape is this window's alone: the page's would leave the settings under
  // it. Its default stays, which sends `cancel`. Heard from `window`, since
  // the focus may have fallen to `body`; a key from another layer passes.
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !(event.target instanceof Node)) return;
    if (event.target === document.body || node.contains(event.target)) event.stopPropagation();
  };
  window.addEventListener("keydown", escape, true);
  node.addEventListener("keydown", stopHeldEnter, true);
  node.showModal();
  return {
    destroy() {
      onremove();
      window.removeEventListener("keydown", escape, true);
      node.removeEventListener("keydown", stopHeldEnter, true);
      if (node.open) node.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    },
  };
}
