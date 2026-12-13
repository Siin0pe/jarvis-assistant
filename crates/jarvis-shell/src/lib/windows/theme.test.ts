// @vitest-environment happy-dom
// The main window draws the theme the core says is in use: read
// from `status`, then followed on `theme.changed`.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreStatus } from "../protocol/CoreStatus";
import { HudStore } from "../stores/hud.svelte";
import { render } from "../ui/test/mount";
import MainWindow from "./MainWindow.svelte";

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

describe("MainWindow theme", () => {
  it("sets the core's appearance on the document, then follows theme.changed", async () => {
    const store = new HudStore({ now: () => 0 });
    const send = async (command: Command): Promise<CommandOutcome> =>
      command.type === "status"
        ? { status: "status", core: { theme: { pluginId: null, appearance: "light" } } as CoreStatus }
        : { status: "rejected", error: { code: "unavailable", command: command.type } };
    render(MainWindow, {
      hud: store.state,
      send,
      windows: { reduce: async () => {}, restore: async () => {}, reduced: async () => false },
      screen: { name: "settings", section: "functions" },
    });
    await settle();
    expect(document.documentElement.dataset.theme).toBe("light");

    store.receive({
      seq: 1,
      tsMs: 1,
      turnId: null,
      event: { type: "theme.changed", theme: { pluginId: null, appearance: "dark" } },
    });
    flushSync();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });
});
