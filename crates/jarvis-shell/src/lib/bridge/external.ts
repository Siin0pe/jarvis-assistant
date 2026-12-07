// Opens a page outside Jarvis (JAR-161): a link the HUD shows, a web
// search's source, opens in the system's browser, never in the webview,
// where a page from the web would run next to the HUD's commands. The shell
// lets the opener plugin open http(s) addresses only, with the default
// program (`capabilities/default.json`).

import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

/** Opens an address in the system's browser. */
export type OpenExternal = (url: string) => Promise<void>;

/**
 * The click handler of a link to `url`: in the app it stops the webview
 * from following the link and hands it to `open`; in a browser (the dev
 * demo) the link opens in a new tab as usual (`target="_blank"`).
 */
export function externalClick(url: string, open: OpenExternal = openUrl, inApp: () => boolean = isTauri) {
  return (event: MouseEvent) => {
    // The main button (`click`) and the middle one (`auxclick`) open it; a
    // right click is for the context menu, back and forward are not ours.
    if (event.button !== 0 && event.button !== 1) return;
    if (!inApp()) return;
    event.preventDefault();
    open(url).catch((error: unknown) => {
      // The shell refused it or no browser is set: nothing else to do from
      // the HUD, and the address is not logged (it may be private).
      console.warn("the link could not be opened", error instanceof Error ? error.name : typeof error);
    });
  };
}
