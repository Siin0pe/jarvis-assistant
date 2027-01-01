// @vitest-environment happy-dom
// The main window outside the demo: the full screen shows the central core
// fed by the core's store.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import App from "../../App.svelte";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { Feed } from "../protocol/Feed";
import type { Notice } from "../protocol/Notice";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import type { SessionSummary } from "../protocol/SessionSummary";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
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
      backend: "cuda",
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

  // The journey opens and closes as the core's onboarding state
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
    expect(find(root, 'select[name="journey-microphone"]')).not.toBeNull();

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
      action: row.querySelector(".title")?.textContent,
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

  it("shows an error notice during the first-launch journey and dismisses it", async () => {
    const store = new HudStore({ now: () => 0 });
    const sent: Command[] = [];
    const send = async (command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "profile.list") return { status: "profiles", profiles: [], active: "8gb" };
      if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
      return { status: "accepted" };
    };
    const root = render(MainWindow, { store, send, windows });
    store.receive({
      seq: 1,
      tsMs: 0,
      turnId: null,
      event: { type: "onboarding.state", state: journey("model", true) },
    });
    store.receive({
      seq: 2,
      tsMs: 1,
      turnId: null,
      event: {
        type: "notice",
        notice: {
          id: "notice-model",
          pluginId: null,
          level: "error",
          text: "Le modèle « gros » n'a pas pu démarrer.",
          spoken: true,
          actions: [],
        },
      },
    });
    flushSync();

    expect(root.querySelectorAll(`section[aria-label="${texts.notices.region}"]`)).toHaveLength(1);
    expect(root.textContent).toContain("Le modèle « gros » n'a pas pu démarrer.");
    find<HTMLButtonElement>(root, ".journey-notices button.dismiss").click();
    await settled();
    expect(sent).toContainEqual({ type: "notice.dismiss", id: "notice-model" });
  });
});

describe("Waiting layer on settings and history", () => {
  const SHORTCUTS: ShortcutStatus[] = [
    { action: "wake", keys: "Control+Space", state: "active" },
    { action: "pause", keys: "Control+Shift+KeyP", state: "active" },
    { action: "stop", keys: "Control+Shift+KeyS", state: "active" },
  ];

  /** One past conversation: without any, the history shows no search field. */
  const PAST: SessionSummary = { id: "session-past", preview: "Note", turnCount: 1, createdAtMs: 0, updatedAtMs: 0 };

  function waitingSender(past: SessionSummary[] = []): { send: (command: Command) => Promise<CommandOutcome>; sent: Command[] } {
    const sent: Command[] = [];
    const send = async (command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "shortcut.list") return { status: "shortcuts", shortcuts: SHORTCUTS };
      if (command.type === "settings.get") return { status: "settings", settings: settings() };
      if (command.type === "memory.list") return { status: "memory", items: [], total: 0, next: null };
      if (command.type === "history.list") return { status: "sessions", sessions: past, next: null };
      if (command.type === "plugin.list") return { status: "plugins", plugins: [] };
      return { status: "accepted" };
    };
    return { send, sent };
  }

  function safeRequest(planId: string): PermissionRequest {
    return {
      plan: {
        id: planId,
        calls: [
          {
            call: {
              id: `call-${planId}`,
              pluginId: "jarvis.notes",
              tool: "notes.add",
              arguments: {},
              decision: null,
              summary: "Ajouter une note",
            },
            summary: "ajouter une note",
            readOnly: false,
            reason: null,
            effect: { changes: true, reversible: true, leaves: false, ask: "never" as const },
            needsValidation: true,
            value: null,
            folder: null,
            always: "tool",
            connection: null,
          },
        ],
        announcement: "",
        untrustedSources: [],
      },
      always: "tool",
      spokenYes: true,
      links: null,
    };
  }

  function emit(store: HudStore, seq: number, turnId: string | null, event: EventEnvelope["event"]): void {
    store.receive({ seq, tsMs: seq * 10, turnId, event });
    flushSync();
  }

  function ended(status: "done" | "failed" | "interrupted"): EventEnvelope["event"] {
    return {
      type: "turn.ended",
      status,
      latency: { firstTokenMs: null, firstWordMs: null, totalMs: 0 },
      error: status === "failed" ? "boom" : null,
    };
  }

  it("opens the approval card on settings and on history, and sends permission.decide", async () => {
    const store = new HudStore({ now: () => 0 });
    store.state.settings = settings({ reducedMotion: true });
    const { send, sent } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "general" } });

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-settings") });

    expect(find(root, "[role=dialog]").textContent).toContain("Ajouter une note ?");
    button(root, texts.approval.run).click();
    await settled();
    expect(sent).toContainEqual({
      type: "permission.decide",
      planId: "plan-settings",
      decision: "allow_once",
      rejected: [],
    });

    emit(store, 3, "turn-1", { type: "permission.decision", planId: "plan-settings", decision: "allow_once", rejected: [] });
    emit(store, 4, null, { type: "ui.show", view: { view: "history" } });
    await settled();

    emit(store, 5, "turn-2", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note 2", lang: "fr" } });
    emit(store, 6, "turn-2", { type: "permission.request", request: safeRequest("plan-history") });

    expect(find(root, "[role=dialog]").textContent).toContain("Ajouter une note ?");
    button(root, texts.approval.no).click();
    await settled();
    expect(sent).toContainEqual({
      type: "permission.decide",
      planId: "plan-history",
      decision: "deny",
      rejected: [],
    });
  });

  it("shows a notice with its plugin action, dismisses it, and omits the update notice", async () => {
    const store = new HudStore({ now: () => 0 });
    const { send, sent } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "general" } });

    emit(store, 1, null, {
      type: "update.state",
      state: { phase: "ready", version: "0.9.0", notes: "Notes", sizeBytes: 1024 },
    });
    expect(root.textContent).not.toContain(texts.updates.readyTitle("0.9.0"));

    const notice: Notice = {
      id: "notice-1",
      pluginId: "jarvis.reminders",
      level: "info",
      text: "Rappel : sortir le linge.",
      spoken: false,
      actions: [{ label: "C'est fait", tool: "reminders.done", arguments: { id: "r-1" } }],
    };
    emit(store, 2, null, { type: "notice", notice });
    expect(root.textContent).toContain("Rappel : sortir le linge.");
    expect(button(root, "C'est fait")).not.toBeNull();

    find<HTMLButtonElement>(root, "button.dismiss").click();
    await settled();
    expect(sent).toContainEqual({ type: "notice.dismiss", id: "notice-1" });

    emit(store, 3, null, { type: "notice.closed", id: "notice-1" });
    expect(root.textContent).not.toContain("Rappel : sortir le linge.");
  });

  it("shows one thing at a time at the bottom right: the card, else the newest notice, else the answer", async () => {
    const store = new HudStore({ now: () => 0 });
    store.state.settings = settings({ reducedMotion: true });
    const { send } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "general" } });
    const info = (id: string, text: string): EventEnvelope["event"] => ({
      type: "notice",
      notice: { id, pluginId: null, level: "info", text, spoken: false, actions: [] },
    });
    const status = find(root, '.waiting [role="status"]');

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "turn.delta", text: "Je note." });
    emit(store, 3, null, info("n-1", "Premier."));
    emit(store, 4, null, info("n-2", "Second."));
    expect(root.textContent).toContain("Second.");
    expect(root.textContent).not.toContain("Premier.");
    expect(status.textContent).not.toContain(texts.answer.answering);

    emit(store, 5, "turn-1", { type: "permission.request", request: safeRequest("plan-one") });
    expect(find(root, "[role=dialog]")).not.toBeNull();
    expect(root.textContent).not.toContain("Second.");
    expect(status.textContent).not.toContain(texts.answer.answering);

    emit(store, 6, "turn-1", { type: "permission.decision", planId: "plan-one", decision: "deny", rejected: [] });
    await settled();
    expect(root.textContent).toContain("Second.");

    emit(store, 7, null, { type: "notice.closed", id: "n-2" });
    emit(store, 8, null, { type: "notice.closed", id: "n-1" });
    expect(status.textContent).toContain(texts.answer.answering);
  });

  it("gives the focus back to the button the card covered", async () => {
    const store = new HudStore({ now: () => 0 });
    store.state.settings = settings({ reducedMotion: true });
    const { send } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "general" } });
    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, null, {
      type: "notice",
      notice: { id: "n-1", pluginId: null, level: "info", text: "Rappel.", spoken: false, actions: [] },
    });
    find(root, ".waiting .notice button").focus();

    emit(store, 3, "turn-1", { type: "permission.request", request: safeRequest("plan-one") });
    expect(root.querySelector(".waiting .notice")).toBeNull();
    emit(store, 4, "turn-1", { type: "permission.decision", planId: "plan-one", decision: "deny", rejected: [] });
    await settled();

    const back = find(root, ".waiting .notice button");
    expect(document.activeElement).toBe(back);
    // The Enter that answered the card, still held, presses nothing.
    const repeated = new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true, cancelable: true });
    back.dispatchEvent(repeated);
    expect(repeated.defaultPrevented).toBe(true);
  });

  it("shows the right answer line for running, finished, failed, and empty turns", () => {
    const store = new HudStore({ now: () => 0 });
    const { send } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "general" } });
    const status = find(root, '.waiting [role="status"]');
    expect(status.textContent?.trim()).toBe("");

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Météo", lang: "fr" } });
    expect(status.textContent?.trim()).toBe("");

    emit(store, 2, "turn-1", { type: "turn.delta", text: "Il fait 18 °C." });
    expect(status.textContent).toContain(texts.answer.answering);
    expect(button(root, texts.answer.show)).not.toBeNull();

    emit(store, 3, "turn-1", ended("done"));
    expect(status.textContent).toContain(texts.answer.answered);
    expect(button(root, texts.answer.show)).not.toBeNull();

    emit(store, 4, "turn-2", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Test", lang: "fr" } });
    emit(store, 5, "turn-2", ended("failed"));
    expect(status.textContent).toContain(texts.answer.failed);
    expect(button(root, texts.answer.show)).not.toBeNull();

    emit(store, 6, "turn-3", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Vide", lang: "fr" } });
    emit(store, 7, "turn-3", ended("done"));
    expect(status.textContent?.trim()).toBe("");
  });

  it("shows the interrupted line when a turn stops mid-answer, and nothing when interrupted without text", () => {
    const store = new HudStore({ now: () => 0 });
    const { send } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "general" } });
    const status = find(root, '.waiting [role="status"]');

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Histoire", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "turn.delta", text: "Il était une fois" });
    emit(store, 3, "turn-1", ended("interrupted"));
    expect(status.textContent).toContain(texts.answer.interrupted);
    expect(status.textContent).not.toContain(texts.answer.answered);
    expect(button(root, texts.answer.show)).not.toBeNull();

    emit(store, 4, "turn-2", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Vide", lang: "fr" } });
    emit(store, 5, "turn-2", ended("interrupted"));
    expect(status.textContent?.trim()).toBe("");
  });

  it("ignores a turn already finished before opening, but shows one still running", () => {
    const finishedStore = new HudStore({ now: () => 0 });
    emit(finishedStore, 1, "turn-old", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Avant", lang: "fr" } });
    emit(finishedStore, 2, "turn-old", { type: "turn.delta", text: "Déjà vue." });
    emit(finishedStore, 3, "turn-old", ended("done"));

    const finishedRoot = render(MainWindow, {
      store: finishedStore,
      send: waitingSender().send,
      windows,
      screen: { name: "settings", section: "general" },
    });
    expect(find(finishedRoot, '.waiting [role="status"]').textContent?.trim()).toBe("");

    // A new turn started afterwards does show.
    emit(finishedStore, 4, "turn-new", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Après", lang: "fr" } });
    emit(finishedStore, 5, "turn-new", { type: "turn.delta", text: "Nouvelle." });
    expect(find(finishedRoot, '.waiting [role="status"]').textContent).toContain(texts.answer.answering);

    const runningStore = new HudStore({ now: () => 0 });
    emit(runningStore, 1, "turn-live", { type: "turn.started", lang: "fr", input: { source: "voice", text: "En cours", lang: "fr" } });
    emit(runningStore, 2, "turn-live", { type: "turn.delta", text: "Je commence." });

    const runningRoot = render(MainWindow, {
      store: runningStore,
      send: waitingSender().send,
      windows,
      screen: { name: "settings", section: "general" },
    });
    expect(find(runningRoot, '.waiting [role="status"]').textContent).toContain(texts.answer.answering);
  });

  it("opens the full screen on « Voir la réponse », even when settings came from the orb", async () => {
    const store = new HudStore({ now: () => 0 });
    const { send } = waitingSender();
    const reduce = vi.fn(async () => {});
    const restore = vi.fn(async () => {});
    const reduced = vi.fn(async () => true);
    const root = render(MainWindow, { store, send, windows: { reduce, restore, reduced } });

    emit(store, 1, null, { type: "ui.show", view: { view: "settings", page: null } });
    await settled();
    expect(root.querySelector(`section[aria-label="${coreTexts.label}"]`)).toBeNull();

    emit(store, 2, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Bonjour", lang: "fr" } });
    emit(store, 3, "turn-1", { type: "turn.delta", text: "Bonjour." });
    emit(store, 4, "turn-1", ended("done"));

    button(root, texts.answer.show).click();
    flushSync();

    expect(root.querySelector(`section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
    expect(reduce).not.toHaveBeenCalled();
  });

  it("takes the focus when the history search is focused and empty, and outside any input on settings", async () => {
    const historyStore = new HudStore({ now: () => 0 });
    const historyRoot = render(MainWindow, {
      store: historyStore,
      send: waitingSender([PAST]).send,
      windows,
      screen: { name: "history" },
    });
    await settled();
    const search = find<HTMLInputElement>(historyRoot, 'input[type="search"]');
    expect(document.activeElement).toBe(search);
    expect(search.value).toBe("");

    emit(historyStore, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(historyStore, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-hist-empty") });
    expect(document.activeElement).toBe(find(historyRoot, "[role=dialog]"));
    expect(find(historyRoot, '.waiting [role="status"]').textContent).not.toContain(texts.approval.waiting);

    const settingsStore = new HudStore({ now: () => 0 });
    const settingsRoot = render(MainWindow, {
      store: settingsStore,
      send: waitingSender().send,
      windows,
      screen: { name: "settings", section: "general" },
    });
    emit(settingsStore, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(settingsStore, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-settings-idle") });
    expect(document.activeElement).toBe(find(settingsRoot, "[role=dialog]"));
  });

  it("keeps the focus in a filled text field, ignores Enter for the card, and announces the card in role=status", async () => {
    const store = new HudStore({ now: () => 0 });
    const { send, sent } = waitingSender([PAST]);
    const root = render(MainWindow, { store, send, windows, screen: { name: "history" } });
    await settled();

    const search = find<HTMLInputElement>(root, 'input[type="search"]');
    search.value = "facture";
    search.focus();

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-filled") });

    expect(find(root, "[role=dialog]")).not.toBeNull();
    expect(document.activeElement).toBe(search);
    expect(find(root, '.waiting [role="status"]').textContent).toContain(texts.approval.waiting);

    search.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    await settled();
    expect(sent.filter((c) => c.type === "permission.decide")).toEqual([]);
  });

  it("leaves the focus on the card when an empty history answers after it", async () => {
    const store = new HudStore({ now: () => 0 });
    const root = render(MainWindow, { store, send: waitingSender().send, windows, screen: { name: "history" } });

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-late-history") });
    await settled();

    expect(find(root, "main h1").textContent).toBe("Historique");
    expect(document.activeElement).toBe(find(root, "[role=dialog]"));
  });

  it("leaves the focus on the card when a retry brings the search field back", async () => {
    const store = new HudStore({ now: () => 0 });
    const waiting = waitingSender([PAST]);
    let refused = false;
    const send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "history.list" && !refused) {
        refused = true;
        return { status: "rejected", error: { code: "history_unavailable" } };
      }
      return await waiting.send(command);
    };
    const root = render(MainWindow, { store, send, windows, screen: { name: "history" } });
    await settled();

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-retry-history") });
    find<HTMLButtonElement>(root, "main .retry").click();
    await settled();

    expect(root.querySelector('input[type="search"]')).not.toBeNull();
    expect(document.activeElement).toBe(find(root, "[role=dialog]"));
  });

  it("keeps recording a shortcut when an approval card opens", async () => {
    const store = new HudStore({ now: () => 0 });
    const { send, sent } = waitingSender();
    const root = render(MainWindow, { store, send, windows, screen: { name: "settings", section: "listening" } });
    await settled();

    const edit = find<HTMLButtonElement>(root, ".command button");
    edit.click();
    flushSync();
    expect(document.activeElement).toBe(edit);
    expect(edit.getAttribute("aria-pressed")).toBe("true");

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-shortcut") });

    expect(find(root, "[role=dialog]")).not.toBeNull();
    expect(document.activeElement).toBe(edit);
    expect(edit.getAttribute("aria-pressed")).toBe("true");

    edit.dispatchEvent(
      new KeyboardEvent("keydown", { code: "KeyQ", key: "Q", ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true }),
    );
    await settled();

    expect(sent).toContainEqual({ type: "shortcut.set", action: "wake", keys: "Control+Shift+KeyQ" });
    expect(sent.filter((c) => c.type === "permission.decide")).toEqual([]);
  });

  it("mounts only one approval card and one notice stack on the full screen", () => {
    const store = new HudStore({ now: () => 0 });
    const { send } = waitingSender();
    const root = render(MainWindow, { store, send, windows });

    emit(store, 1, "turn-1", { type: "turn.started", lang: "fr", input: { source: "voice", text: "Note", lang: "fr" } });
    emit(store, 2, "turn-1", { type: "permission.request", request: safeRequest("plan-full") });
    emit(store, 3, null, {
      type: "notice",
      notice: { id: "n-full", pluginId: null, level: "info", text: "Info.", spoken: false, actions: [] },
    });

    expect(root.querySelectorAll("[role=dialog]")).toHaveLength(1);
    expect(root.querySelectorAll(`section[aria-label="${texts.notices.region}"]`)).toHaveLength(1);
  });
});

describe("Escape in the settings' fields", () => {
  async function mountedSettings() {
    const store = new HudStore({ now: () => 0 });
    const reduce = vi.fn(async () => {});
    const send = async (command: Command): Promise<CommandOutcome> => {
      if (command.type === "permission.settings") {
        return {
          status: "permission_settings",
          settings: { revision: 1, rules: [], protectedFolders: [], forbiddenFolders: [], folderDeletion: false },
          dataFolder: "/home/me/.local/share/jarvis",
        };
      }
      return { status: "accepted" };
    };
    const root = render(MainWindow, {
      store,
      send,
      windows: { reduce, restore: async () => {}, reduced: async () => false },
      screen: { name: "settings", section: "privacy" },
    });
    await settled();
    return { root, field: find<HTMLInputElement>(root, "form input"), reduce };
  }

  function press(target: EventTarget, key: string): KeyboardEvent {
    const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
    target.dispatchEvent(event);
    return event;
  }

  it("leaves a filled field on the first Escape, keeps its text, and closes the settings on the second", async () => {
    const { root, field, reduce } = await mountedSettings();
    field.value = "/tmp/notes";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.focus();
    flushSync();

    const first = press(field, "Escape");
    await settled();

    expect(first.defaultPrevented).toBe(true);
    expect(document.activeElement).not.toBe(field);
    expect(root.querySelector("form input")).toBe(field);
    expect(field.value).toBe("/tmp/notes");
    expect(reduce).not.toHaveBeenCalled();

    press(window, "Escape");
    await settled();

    expect(root.querySelector("form input")).toBeNull();
    expect(find(root, `section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
    expect(reduce).not.toHaveBeenCalled();
  });

  it("closes the settings on Escape in an empty field", async () => {
    const { root, field } = await mountedSettings();
    field.focus();
    flushSync();

    press(field, "Escape");
    await settled();

    expect(root.querySelector("form input")).toBeNull();
    expect(find(root, `section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
  });

  it("closes the settings on Escape in a checked box", async () => {
    const { root, field } = await mountedSettings();
    field.type = "checkbox";
    field.checked = true;
    field.focus();
    flushSync();

    press(field, "Escape");
    await settled();

    expect(root.querySelector("form input")).toBeNull();
    expect(find(root, `section[aria-label="${coreTexts.label}"]`)).not.toBeNull();
  });
});

describe("App outside the demo", () => {
  it("mounts the main window with the core outside the demo", async () => {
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
    } finally {
      error.mockRestore();
      warn.mockRestore();
    }
  });
});
