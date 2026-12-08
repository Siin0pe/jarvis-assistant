// What the orb's right-click menu asks (JAR-188): the tray icon's actions
// (JAR-186), each one a protocol command, but « Quitter » which ends Jarvis
// as the tray's item does (`windows/quit.ts`). A leaf: no Svelte, no Tauri,
// so every choice is tested alone.

import type { Command } from "../protocol/Command";
import type { ListenState } from "../protocol/ListenState";

/** An item of the menu, in the order shown. */
export type OrbMenuItem = "open" | "listen" | "stop" | "settings" | "quit";

/** Every item, in the menu's order. */
export const ORB_MENU_ITEMS: readonly OrbMenuItem[] = ["open", "listen", "stop", "settings", "quit"];

/** What an item asks. */
export type OrbMenuChoice =
  /** A command for the core. */
  | { kind: "send"; command: Command }
  /** End Jarvis, through the same `AppHandle::exit` the tray's item runs. */
  | { kind: "quit" };

/**
 * What `item` asks while Jarvis is `listen`. The listening item does what
 * its words said when the user chose it: at rest a pause changes nothing
 * (`ListenController::pause`), so it starts listening, as the tray's does.
 */
export function choose(item: OrbMenuItem, listen: ListenState | null): OrbMenuChoice {
  const show = (screen: "fullscreen" | "settings"): OrbMenuChoice => ({
    kind: "send",
    command: { type: "hud.show", screen, page: null },
  });
  switch (item) {
    case "open":
      return show("fullscreen");
    case "settings":
      return show("settings");
    case "stop":
      return { kind: "send", command: { type: "speech.stop" } };
    case "listen":
      return {
        kind: "send",
        command: listen === "active" ? { type: "listen.pause" } : { type: "listen.wake" },
      };
    case "quit":
      return { kind: "quit" };
  }
}
