// The window as a modal dialog: its keys, and the focus given back when it goes.

export function presentModal(node: HTMLDialogElement, onremove: () => void) {
  const previous = document.activeElement;
  // Escape is this window's alone: the page's would leave the settings under
  // it. Its default stays, which sends `cancel`. Heard from `window`, since
  // the focus may have fallen to `body`; a key from another layer passes.
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !(event.target instanceof Node)) return;
    if (event.target === document.body || node.contains(event.target)) event.stopPropagation();
  };
  // A key held down on one screen must not press the next screen's button.
  // Stopped on the way down, before any step's own handler.
  const held = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !event.repeat) return;
    event.preventDefault();
    event.stopPropagation();
  };
  window.addEventListener("keydown", escape, true);
  node.addEventListener("keydown", held, true);
  node.showModal();
  return {
    destroy() {
      onremove();
      window.removeEventListener("keydown", escape, true);
      node.removeEventListener("keydown", held, true);
      if (node.open) node.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    },
  };
}
