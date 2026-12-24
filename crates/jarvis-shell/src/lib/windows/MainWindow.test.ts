// @vitest-environment happy-dom
// The main window outside the demo: the full screen shows the central core
// fed by the core's store.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import App from "../../App.svelte";
import { loadFixture } from "../demo/fixtures";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Feed } from "../protocol/Feed";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { MachineState } from "../protocol/MachineState";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { coreTexts, texts } from "../texts";
import { find, render } from "../ui/test/mount";
import MainWindow from "./MainWindow.svelte";

const windows = { reduce: async () => {}, restore: async () => {}, reduced: async () => false };
const refuse = async (command: Command): Promise<CommandOutcome> => ({
  status: "rejected",
  error: { code: "unavailable", command: command.type },
});

const STEPS: OnboardingStep[] = [
  "folder",
  "welcome",
  "machine",
  "model",
  "voice",
  "microphone",
  "download",
  "ready",
];

function journey(step: OnboardingStep, open: boolean): OnboardingState {
  return { steps: STEPS, step, open, relaunched: false, machine: null, models: [], profileChosen: false, modelsFolder: null };
}

function item(part: ModelPart, status: ModelItemStatus, done = 0, total = 100): ModelItem {
  return { modelId: `${part}-model`, part, lang: null, status, doneBytes: done, totalBytes: total };
}

function install(phase: InstallPhase, items: ModelItem[]): ModelInstall {
  return {
    phase,
    items,
    doneBytes: items.reduce((sum, one) => sum + one.doneBytes, 0),
    totalBytes: items.reduce((sum, one) => sum + one.totalBytes, 0),
    remainingMs: null,
    error: null,
  };
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (!found) throw new Error(`nothing says ${label}`);
  return found;
}

async function settled(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

function machine(): MachineState {
  return {
    card: {
      name: "NVIDIA GeForce RTX 5080",
      vramTotalMib: 16_303,
      vramFreeMib: 15_279,
      driverVersion: "580.65.06",
    },
    processor: null,
    memoryTotalMib: null,
    driverMinimum: 580,
    driverTooOld: false,
    proposedProfile: "16gb",
    belowSmallestTier: false,
    broughtModelMaxMib: 15_279,
    recommendedRecognition: "medium",
  };
}
describe("MainWindow outside the demo", () => {
  it("shows the central core of the store it is given", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    const core = find(root, `section[aria-label="${coreTexts.label}"]`);
    expect(core.textContent).toContain(coreTexts.rest.title);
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

  it("draws a popup on the store's clock, and tells its age on the calendar's", async () => {
    const shown = (await loadFixture("popup_file_change"))?.[0];
    if (shown === undefined || shown.event.type !== "popup.shown" || shown.event.surface.kind !== "file_change") {
      throw new Error("the fixture does not show a file change");
    }
    const calendarMs = shown.event.surface.changedAtMs + 5 * 60_000;
    const store = new HudStore({ now: () => shown.tsMs });
    const root = render(MainWindow, { store, send: refuse, windows, clock: { now: () => calendarMs } });
    store.receive(shown);
    flushSync();
    // Just shown: no line is in yet, which the calendar's time would not tell.
    expect(find(root, ".line").style.opacity).toBe("0");
    expect(find(root, "dialog").textContent).toContain("il y a 5 minutes");
  });

  // Escape leads from the full screen to the orb.
  it("shows the orb on Escape from the full screen", () => {
    const reduce = vi.fn(async () => {});
    render(MainWindow, { store: new HudStore({ now: () => 0 }), send: refuse, windows: { ...windows, reduce } });
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(reduce).toHaveBeenCalledOnce();
  });

  it("stays on the screen on the Escape that ends an input method's composition", () => {
    const reduce = vi.fn(async () => {});
    render(MainWindow, { store: new HudStore({ now: () => 0 }), send: refuse, windows: { ...windows, reduce } });
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", isComposing: true }));
    expect(reduce).not.toHaveBeenCalled();
  });

  // The journey (ADR-0072) opens and closes as the core's onboarding state
  // says; `models.state` alone opens nothing.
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

  it("mounts the model step's catalogue in the main window", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: {
        type: "onboarding.state",
        state: {
          ...journey("model", true),
          models: [
            {
              profile: "16gb",
              name: "Qwen3.8-27B",
              downloadBytes: 14_074_000_992,
              vramMib: 14_848,
              contextBytesPerToken: 34_816,
              cardGib: 16,
              strength: "largeDense",
              fits: true,
              fitsDisk: true,
            },
          ],
        },
      },
    });
    flushSync();
    expect(root.textContent).toContain("Qwen3.8-27B");
    expect(root.textContent).toContain("14,1 Go"); // Téléchargement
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
    // The step is mounted in the real window, with the snapshot's settings.
    expect(root.textContent).toContain(texts.journey.voiceStep.language);
    expect([...root.querySelectorAll(".language")].map((one) => one.textContent?.trim())).toEqual([
      "Français",
      "Anglais",
    ]);
  });

  // The microphone step, mounted in the real window: its list, the
  // level the store relays and the wake the store reports.
  it("mounts the microphone step with the core's level and one « Jarvis » heard", async () => {
    const store = new HudStore({ now: () => 0 });
    const send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "audio.devices") {
        return { status: "audio_devices", devices: [{ id: "mic-a", name: "Micro interne", isDefault: true, processed: false }] };
      }
      if (command.type === "settings.get") return { status: "settings", settings: settings({ revision: 4 }) };
      if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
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

  // The download step, mounted in the real window: the progress the
  // store relays, the pause, and a pause the first snapshot reports (Jarvis
  // was closed during the download and resumes at the same byte).
  it("mounts the download step with the models' progress, and pauses from it", async () => {
    const store = new HudStore({ now: () => 0 });
    const sent: Command[] = [];
    const send = async (command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
      return { status: "accepted" };
    };
    const root = render(MainWindow, { store, send, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("download", true) },
    });
    store.receive({
      seq: 2,
      tsMs: 1,
      turnId: null,
      event: {
        type: "models.state",
        install: install("running", [
          item("language", { state: "downloading" }, 7_400_000_000, 11_600_000_000),
          item("listening", { state: "ready" }, 10, 10),
        ]),
      },
    });
    flushSync();

    expect(find(root, "h1").textContent).toBe("Le téléchargement");
    expect(root.textContent).toContain("7,4 Go sur 11,6 Go");
    button(root, "Mettre en pause").click();
    await settled();
    expect(sent).toContainEqual({ type: "models.pause" });
  });

  it("shows a download the first snapshot says was paused, with its byte kept", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const store = new HudStore({ now: () => 0 });
    store.reload({
      ...feed,
      status: {
        ...feed.status,
        onboarding: journey("download", true),
        models: install("paused", [
          item("language", { state: "waiting" }, 7_400_000_000, 11_600_000_000),
        ]),
      },
    });

    const root = render(MainWindow, { store, send: refuse, windows });
    flushSync();

    expect(root.textContent).toContain("Téléchargement en pause");
    expect(root.textContent).toContain("7,4 Go sur 11,6 Go");
    expect(button(root, "Reprendre")).not.toBeNull();
  });

  it("shows the welcome step's words in the app window, from the core's state", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("welcome", true) },
    });
    flushSync();

    expect(root.textContent).toContain("Jarvis répond à ta voix et agit pour toi.");
  });

  it("shows what the core found of the machine in the app window", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: {
        type: "onboarding.state",
        state: { ...journey("machine", true), machine: { ...machine(), driverTooOld: true } },
      },
    });
    flushSync();

    expect(root.textContent).toContain("Mets à jour ton pilote NVIDIA");
  });

  // The ready step, mounted in the real window: the shortcuts of
  // the user's own settings, as the core reports them, never the HUD's.
  it("mounts the ready step with the shortcuts the core reports", () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: refuse, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("ready", true) },
    });
    store.receive({
      seq: 2,
      tsMs: 1,
      turnId: null,
      event: {
        type: "shortcuts.state",
        shortcuts: [
          { action: "wake", keys: "Control+Shift+KeyQ", state: "active" },
          { action: "pause", keys: "Alt+Shift+Digit7", state: "active" },
          { action: "stop", keys: "Control+Shift+KeyK", state: "active" },
        ],
      },
    });
    flushSync();

    const rows = [...root.querySelectorAll(".shortcuts .row")].map((row) => ({
      action: row.querySelector(".action")?.textContent,
      spoken: row.querySelector(".visually-hidden")?.textContent,
    }));
    expect(rows).toEqual([
      { action: "M'appeler", spoken: "Raccourci : Ctrl + Maj + Q" },
      { action: "Me mettre en pause", spoken: "Raccourci : Alt + Maj + 7" },
      { action: "M'arrêter", spoken: "Raccourci : Ctrl + Maj + K" },
    ]);
    expect(root.textContent).toContain("Jarvis, quelle heure est-il ?");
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
    // Outside Tauri, `TauriSource` and `loadPlugins` fail to reach the core and
    // log it; filter only those two messages so any real failure still surfaces.
    const realError = console.error.bind(console);
    const realWarn = console.warn.bind(console);
    const error = vi.spyOn(console, "error").mockImplementation((first: unknown, ...rest: unknown[]) => {
      if (first === "the core's event feed failed") return;
      realError(first, ...rest);
    });
    const warn = vi.spyOn(console, "warn").mockImplementation((first: unknown, ...rest: unknown[]) => {
      if (first === "plugin.list did not reach the core") return;
      realWarn(first, ...rest);
    });
    try {
      const root = render(App, {});
      await new Promise((resolve) => setTimeout(resolve, 0));
      flushSync();
      expect(root.querySelector(`section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
      expect(root.textContent).not.toContain("Diagnostic du pont");
    } finally {
      error.mockRestore();
      warn.mockRestore();
    }
  });
});
