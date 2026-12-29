// @vitest-environment happy-dom
// Both windows draw the theme the core says is in use. The main window reads
// it from `status`, then both follow `theme.changed` on their store.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreStatus } from "../protocol/CoreStatus";
import { HudStore } from "../stores/hud.svelte";
import { render } from "../ui/test/mount";
import MainWindow from "./MainWindow.svelte";
import OrbWindow from "./OrbWindow.svelte";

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

describe("OrbWindow theme", () => {
  it("is dark until the core says otherwise, then follows theme.changed", () => {
    delete document.documentElement.dataset.theme;
    const store = new HudStore({ now: () => 0 });
    render(OrbWindow, { onopen: () => {}, store });
    flushSync();
    expect(document.documentElement.dataset.theme).toBe("dark");

    store.receive({
      seq: 1,
      tsMs: 1,
      turnId: null,
      event: { type: "theme.changed", theme: { pluginId: null, appearance: "light" } },
    });
    flushSync();
    expect(document.documentElement.dataset.theme).toBe("light");
  });
});
