// What the orb's right-click menu asks: the tray icon's actions and
// Jarvis's voice, cut or restored, each one a protocol command, but « Quitter » which ends Jarvis
// as the tray's item does (`windows/quit.ts`). A leaf: no Svelte, no Tauri,
// so every choice is tested alone.

import type { Command } from "../protocol/Command";
import type { ListenState } from "../protocol/ListenState";

/** An item of the menu, in the order shown. */
export type OrbMenuItem = "open" | "listen" | "stop" | "voice" | "settings" | "quit";

/** Every item, in the menu's order. */
const ORB_MENU_ITEMS: readonly OrbMenuItem[] = ["open", "listen", "stop", "voice", "settings", "quit"];

/** What the core says the items' words and commands follow; `null` before it did. */
export interface OrbMenuState {
  /** The listening state. */
  listen: ListenState | null;
  /** Whether Jarvis answers aloud. */
  voiceOutput: boolean | null;
  /** Whether Jarvis works or speaks: « Arrêter la voix » takes the listening item's place. */
  busy: boolean;
}

/**
 * The items shown: stop while Jarvis is busy, else the listening one; the
 * voice's only once the core said whether it is on.
 */
export function menuItems({ voiceOutput, busy }: OrbMenuState): readonly OrbMenuItem[] {
  const hidden: OrbMenuItem = busy ? "listen" : "stop";
  return ORB_MENU_ITEMS.filter((item) => item !== hidden && (item !== "voice" || voiceOutput !== null));
}

/** What an item asks. */
export type OrbMenuChoice =
  /** A command for the core. */
  | { kind: "send"; command: Command }
  /** End Jarvis, through the same `AppHandle::exit` the tray's item runs. */
  | { kind: "quit" };

/**
 * What `item` asks in this state. The listening and voice items do what
 * their words said when the user chose them: at rest a pause changes nothing
 * (`ListenController::pause`), so it starts listening, as the tray's does; a
 * voice the core said nothing of, which the menu does not offer, is cut.
 */
export function choose(item: OrbMenuItem, { listen, voiceOutput }: OrbMenuState): OrbMenuChoice {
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
    case "voice":
      return { kind: "send", command: { type: "voice.output", enabled: voiceOutput === false } };
    case "listen":
      return {
        kind: "send",
        command: listen === "active" ? { type: "listen.pause" } : { type: "listen.wake" },
      };
    case "quit":
      return { kind: "quit" };
  }
}
