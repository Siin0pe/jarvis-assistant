// What the orb's menu asks (JAR-188): the tray icon's actions (JAR-186),
// each one a protocol command, and « Quitter » through the same exit.
import { describe, expect, it } from "vitest";
import type { Command } from "../protocol/Command";
import type { ListenState } from "../protocol/ListenState";
import { choose } from "./orb_menu";

/** The command an item sends; a quit names it, which the test rejects. */
function command(item: Parameters<typeof choose>[0], listen: ListenState | null = "idle"): Command {
  const choice = choose(item, listen);
  if (choice.kind !== "send") throw new Error(`${item} does not send a command`);
  return choice.command;
}

describe("the orb's menu", () => {
  it("opens the full screen and the settings through hud.show", () => {
    expect(command("open")).toEqual({ type: "hud.show", screen: "fullscreen", page: null });
    expect(command("settings")).toEqual({ type: "hud.show", screen: "settings", page: null });
  });

  it("stops the voice without stopping the turn", () => {
    expect(command("stop")).toEqual({ type: "speech.stop" });
  });

  it("pauses a conversation and starts or resumes a silent one", () => {
    expect(command("listen", "active")).toEqual({ type: "listen.pause" });
    expect(command("listen", "paused")).toEqual({ type: "listen.wake" });
    // At rest a pause changes nothing: the item starts listening, as the tray's.
    expect(command("listen", "idle")).toEqual({ type: "listen.wake" });
    // Before the core said anything, listening is the safe choice.
    expect(command("listen", null)).toEqual({ type: "listen.wake" });
  });

  it("quits Jarvis as the tray icon's item does", () => {
    for (const listen of ["idle", "active", "paused", null] as const) {
      expect(choose("quit", listen)).toEqual({ kind: "quit" });
    }
  });
});
