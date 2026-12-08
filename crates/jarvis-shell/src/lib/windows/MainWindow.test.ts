// @vitest-environment happy-dom
// The main window outside the demo (JAR-180): the full screen shows the
// central core fed by the core's store, never the bridge's diagnostic page.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import App from "../../App.svelte";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { HudStore } from "../stores/hud.svelte";
import { coreTexts } from "../texts";
import { find, render } from "../ui/test/mount";
import MainWindow from "./MainWindow.svelte";

const windows = { reduce: async () => {}, restore: async () => {} };
const refuse = async (command: Command): Promise<CommandOutcome> => ({
  status: "rejected",
  error: { code: "unavailable", command: command.type },
});

describe("MainWindow outside the demo", () => {
  it("shows the central core of the store it is given", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    const core = find(root, `section[aria-label="${coreTexts.label}"]`);
    expect(core.textContent).toContain(coreTexts.rest.title);
    expect(root.textContent).not.toContain("Diagnostic du pont");
  });

  it("shows the core at once, with no entry, whatever the store's clock", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    const layer = find(root, `section[aria-label="${coreTexts.label}"]`).parentElement;
    expect(layer?.style.opacity).toBe("1");
  });

  it("follows the store: listening moves the core off rest", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({ seq: 1, tsMs: 0, turnId: null, event: { type: "listen.state", state: "active" } });
    flushSync();
    expect(find(root, `section[aria-label="${coreTexts.label}"]`).textContent).toContain(coreTexts.listening.title);
  });

  // The header has no « Réduire » button (JAR-194): the key is the way.
  it("shows the orb on Escape from the full screen", () => {
    const reduce = vi.fn(async () => {});
    render(MainWindow, { store: new HudStore({ now: () => 0 }), send: refuse, windows: { ...windows, reduce } });
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(reduce).toHaveBeenCalledOnce();
  });
});

describe("App outside the demo", () => {
  it("mounts the main window with the core, not the bridge's page", async () => {
    const root = render(App, {});
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(root.querySelector(`section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
    expect(root.textContent).not.toContain("Diagnostic du pont");
  });
});
