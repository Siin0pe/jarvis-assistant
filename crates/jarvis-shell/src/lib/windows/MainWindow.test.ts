// @vitest-environment happy-dom
// The main window outside the demo (JAR-180): the full screen shows the
// central core fed by the core's store, never the bridge's diagnostic page.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import App from "../../App.svelte";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Feed } from "../protocol/Feed";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { coreTexts } from "../texts";
import { find, render } from "../ui/test/mount";
import MainWindow from "./MainWindow.svelte";

const windows = { reduce: async () => {}, restore: async () => {} };
const refuse = async (command: Command): Promise<CommandOutcome> => ({
  status: "rejected",
  error: { code: "unavailable", command: command.type },
});

const STEPS: OnboardingStep[] = [
  "welcome",
  "machine",
  "model",
  "voice",
  "microphone",
  "download",
  "ready",
];

function journey(step: OnboardingStep, open: boolean): OnboardingState {
  return { steps: STEPS, step, open, relaunched: false, machine: null };
}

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

  // The journey (JAR-263, ADR-0072): the core says whether it is open, and
  // the window follows. `models.state` no longer opens anything by itself.
  it("opens the journey when the core says it is open", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("model", true) },
    });
    flushSync();
    expect(find(root, "h1").textContent).toBe("Le modèle");
    expect(root.querySelector('nav[aria-label="Étapes de l\'accueil"]')).not.toBeNull();
  });

  it("opens the journey from the core's first snapshot", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const store = new HudStore({ now: () => 0 });
    store.reload({ ...feed, status: { ...feed.status, onboarding: journey("voice", true) } });

    const root = render(MainWindow, { store, send: refuse, windows });
    flushSync();

    expect(find(root, "h1").textContent).toBe("Langue et voix");
  });

  // The microphone step (JAR-267), mounted in the real window: its list, the
  // level the store relays and the wake the store reports.
  it("mounts the microphone step with the core's level and one « Jarvis » heard", async () => {
    const store = new HudStore({ now: () => 0 });
    const send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "audio.devices") {
        return { status: "audio_devices", devices: [{ id: "mic-a", name: "Micro interne", isDefault: true }] };
      }
      if (command.type === "settings.get") return { status: "settings", settings: settings({ revision: 4 }) };
      return { status: "accepted" };
    };
    const root = render(MainWindow, { store, send, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("microphone", true) },
    });
    flushSync();
    await new Promise((resolve) => setTimeout(resolve, 0));
    flushSync();
    expect(find(root, "#journey-microphone")).not.toBeNull();

    store.receive({ seq: 2, tsMs: 1, turnId: null, event: { type: "voice.level", input: 37, output: 0 } });
    flushSync();
    expect(find(root, '[role="meter"]').getAttribute("aria-valuenow")).toBe("37");

    store.receive({ seq: 3, tsMs: 2, turnId: null, event: { type: "listen.woke", source: "wake_word" } });
    flushSync();
    expect(root.textContent).toContain("Jarvis t'a entendu.");
  });

  it("never opens it when the core says the journey is closed", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("ready", false) },
    });
    flushSync();
    expect(root.querySelector('nav[aria-label="Étapes de l\'accueil"]')).toBeNull();
    expect(root.querySelector(`section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
  });

  it("leaves the journey as soon as the core ends it", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("welcome", true) },
    });
    flushSync();
    expect(find(root, "h1").textContent).toBe("Bienvenue");

    store.receive({
      seq: 2,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("ready", false) },
    });
    flushSync();
    expect(root.querySelector(`section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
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
