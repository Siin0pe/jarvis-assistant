// What the webview offers as a browser, kept out of every window of Jarvis.
// Its context menu (Retour, Actualiser, Imprimer…) has no Tauri option:
// a `contextmenu` handler cancels it, as the script that
// `tauri-plugin-prevent-default` 6.0.2 injects does (its `CONTEXT_MENU`
// flag); the plugin itself would ask Rust 1.95, above the MSRV. A part that
// draws a menu of its own (the orb's) still gets the event: this one only
// cancels the default.
// The browser's keys (F5, Ctrl+R, Ctrl+P) are cut by `tauri.conf.json`'s
// `browserAcceleratorKeys`.

/** Cancels the webview's own context menu everywhere under `target`. */
export function withoutBrowserMenu(target: Pick<EventTarget, "addEventListener">): void {
  target.addEventListener("contextmenu", (event) => event.preventDefault());
}
