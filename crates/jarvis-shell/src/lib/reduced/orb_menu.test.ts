// What the orb's menu asks: the tray icon's actions and Jarvis's
// voice, cut or restored, each one a protocol command, and « Quitter » through the same exit.
import { describe, expect, it } from "vitest";
import type { Command } from "../protocol/Command";
import { choose, menuItems, type OrbMenuState } from "./orb_menu";

/** The command an item sends; a quit names it, which the test rejects. */
function command(item: Parameters<typeof choose>[0], state: Partial<OrbMenuState> = {}): Command {
  const choice = choose(item, { listen: "idle", voiceOutput: true, busy: false, ...state });
  if (choice.kind !== "send") throw new Error(`${item} does not send a command`);
  return choice.command;
}

describe("the orb's menu", () => {
  it("opens the full screen and the settings through hud.show", () => {
    expect(command("open")).toEqual({ type: "hud.show", screen: "fullscreen", page: null });
    expect(command("settings")).toEqual({ type: "hud.show", screen: "settings", page: null });
  });

  it("offers stop while Jarvis is busy, in the listening item's place", () => {
    const items = (busy: boolean) => menuItems({ listen: "active", voiceOutput: true, busy });
    expect(items(false)).toEqual(["open", "listen", "voice", "settings", "quit"]);
    expect(items(true)).toEqual(["open", "stop", "voice", "settings", "quit"]);
  });

  it("stops the voice without stopping the turn", () => {
    expect(command("stop")).toEqual({ type: "speech.stop" });
  });

  it("pauses a conversation and starts or resumes a silent one", () => {
    expect(command("listen", { listen: "active" })).toEqual({ type: "listen.pause" });
    expect(command("listen", { listen: "paused" })).toEqual({ type: "listen.wake" });
    // At rest a pause changes nothing: the item starts listening, as the tray's.
    expect(command("listen", { listen: "idle" })).toEqual({ type: "listen.wake" });
    // Before the core said anything, listening is the safe choice.
    expect(command("listen", { listen: null })).toEqual({ type: "listen.wake" });
  });

  it("cuts the voice, and restores one that is cut", () => {
    expect(command("voice", { voiceOutput: true })).toEqual({ type: "voice.output", enabled: false });
    expect(command("voice", { voiceOutput: false })).toEqual({ type: "voice.output", enabled: true });
    // Not offered before the core said anything; silence is the safe choice.
    expect(command("voice", { voiceOutput: null })).toEqual({ type: "voice.output", enabled: false });
  });

  it("quits Jarvis as the tray icon's item does", () => {
    for (const listen of ["idle", "active", "paused", null] as const) {
      expect(choose("quit", { listen, voiceOutput: true, busy: false })).toEqual({ kind: "quit" });
    }
  });
});
