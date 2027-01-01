// @vitest-environment happy-dom
// The first-launch journey's frame (ADR-0072): the rail the core
// sends, Previous and Next, the title each step lands on and the announcement
// of the move, and the download bar under the steps.
import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import { LANGUAGES } from "../i18n";
import { setLanguage } from "../language.svelte";
import type { Command } from "../protocol/Command";
import type { CommandError } from "../protocol/CommandError";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { MachineState } from "../protocol/MachineState";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import type { WakeSource } from "../protocol/WakeSource";
import type { Since } from "../stores/hud";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import Journey from "./Journey.svelte";
import JourneyFixture from "./test/JourneyFixture.svelte";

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

function journey(step: OnboardingStep, open = true, relaunched = false): OnboardingState {
  return { steps: STEPS, step, open, relaunched, machine: null, models: [], profileChosen: false, modelsFolder: null };
}

/** The journey on a 16 GiB card, its catalogue proposed `16gb`. */
function onCard(step: OnboardingStep, profileChosen = false): OnboardingState {
  return {
    ...journey(step),
    profileChosen,
    machine: {
      card: {
        name: "NVIDIA GeForce RTX 5080",
        backend: "cuda",
        vramTotalMib: 16_303,
        vramFreeMib: 14_100,
        driverVersion: "580.65.06",
      },
      processor: null,
      memoryTotalMib: null,
      driverMinimum: 580,
      driverTooOld: false,
      proposedProfile: "16gb",
      belowSmallestTier: false,
      recommendedRecognition: "medium",
    },
    models: [
      {
        profile: "4gb",
        name: "Qwen3.5-4B",
        downloadBytes: 3_413_361_504,
        vramMib: 4_301,
        contextBytesPerToken: 17_408,
        cardGib: 4,
        strength: "toolUse",
        fits: true,
        fitsDisk: true,
      },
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
      {
        profile: "32gb",
        name: "Qwen4-35B-A3B",
        downloadBytes: 33_512_032_704,
        vramMib: 21_709,
        contextBytesPerToken: 10_880,
        cardGib: 32,
        strength: "mostCapable",
        fits: false,
        fitsDisk: true,
      },
    ],
  };
}

function item(
  part: ModelPart,
  status: ModelItemStatus,
  doneBytes = 0,
  totalBytes = 100,
): ModelItem {
  return { modelId: `${part}-model`, part, lang: null, status, doneBytes, totalBytes };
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

/** The language model downloading 7,4 Go of 12,7 Go with its vision part. */
function downloading(): ModelInstall {
  return install("running", [
    item("language", { state: "downloading" }, 7_400_000_000, 11_600_000_000),
    item("vision", { state: "waiting" }, 0, 1_100_000_000),
    item("listening", { state: "ready" }, 10, 10),
    item("voice", { state: "ready" }, 20, 20),
  ]);
}

function sink(answer: CommandOutcome = { status: "accepted" }): { sent: Command[]; send: Send } {
  const sent: Command[] = [];
  const send: Send = async (command) => {
    sent.push(command);
    // The model step reads the profiles when it mounts; the catalogue is in
    // the journey's state, so an empty list is enough here.
    if (command.type === "profile.list") {
      return { status: "profiles", profiles: [], active: "8gb" };
    }
    return answer;
  };
  return { sent, send };
}

function refusal(step: OnboardingStep): CommandOutcome {
  const error: CommandError = { code: "onboarding_refused", step, reason: "the core's reason" };
  return { status: "rejected", error };
}

/** The microphone step's two commands, answered as the core would. */
function microphoneSink(): { sent: Command[]; send: Send } {
  const sent: Command[] = [];
  const current = settings({ revision: 4 });
  const send: Send = async (command) => {
    sent.push(command);
    if (command.type === "audio.devices") {
      return { status: "audio_devices", devices: [{ id: "mic-a", name: "Micro interne", isDefault: true, processed: false }] };
    }
    if (command.type === "settings.get") return { status: "settings", settings: current };
    return { status: "accepted" };
  };
  return { sent, send };
}

function machine(overrides: Partial<MachineState> = {}): MachineState {
  return {
    card: {
      name: "NVIDIA GeForce RTX 5080",
      backend: "cuda",
      vramTotalMib: 16_303,
      vramFreeMib: 15_279,
      driverVersion: "580.65.06",
    },
    processor: { name: "AMD Ryzen 9 9950X 16-Core Processor", cores: 16, threads: 32, avx2: true },
    memoryTotalMib: 65_154,
    driverMinimum: 580,
    driverTooOld: false,
    proposedProfile: "16gb",
    belowSmallestTier: false,
    recommendedRecognition: "medium",
    ...overrides,
  };
}

function machineStep(machineState: MachineState | null): OnboardingState {
  return { ...journey("machine"), machine: machineState };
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

describe("the journey's frame", () => {
  it("says what Jarvis does", () => {
    const root = render(Journey, { journey: journey("welcome") });

    expect(root.textContent).toContain("Jarvis répond à ta voix et agit pour toi.");
    expect(root.querySelector(".lead")).toBeNull();
  });

  /** A core that keeps the settings it accepts, for the language choice. */
  function settingsCore(
    start: CoreSettings = settings({ revision: 4 }),
    refusal?: CommandOutcome,
  ): { send: Send; sent: Command[]; held: () => CoreSettings } {
    const sent: Command[] = [];
    let held = start;
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "settings.get") return { status: "settings", settings: held };
      if (command.type === "settings.update") {
        if (refusal !== undefined) return refusal;
        held = { ...command.settings, revision: held.revision + 1 };
        return { status: "accepted" };
      }
      return { status: "accepted" };
    };
    return { send, sent, held: () => held };
  }

  it("offers the language on the first screen and the welcome step, from Lang's list", async () => {
    const current = settings({ revision: 4 });
    for (const step of ["folder", "welcome"] as const) {
      const { send } = settingsCore(current);
      const root = render(Journey, { journey: journey(step), settings: current, send });
      const buttons = [...root.querySelectorAll<HTMLButtonElement>(".language")];
      expect(buttons.map((one) => one.textContent?.trim())).toEqual(
        LANGUAGES.map((language) => texts.languages.name(language)),
      );
      expect(buttons.filter((one) => one.getAttribute("aria-pressed") === "true").map((one) => one.textContent?.trim())).toEqual([
        texts.languages.name(current.language),
      ]);
    }
  });

  it("sends the language chosen on the first screen, applied at once", async () => {
    const current = settings({ revision: 4 });
    const { send, sent, held } = settingsCore(current);
    const chosen = LANGUAGES.find((language) => language !== current.language);
    if (chosen === undefined) throw new Error("only one language");
    const root = render(Journey, { journey: journey("folder"), settings: current, send });

    button(root, texts.languages.name(chosen)).click();
    await settled();

    expect(sent).toContainEqual({
      type: "settings.update",
      settings: { ...current, language: chosen },
    });
    expect(held().language).toBe(chosen);
    expect(
      [...root.querySelectorAll<HTMLButtonElement>('.language[aria-pressed="true"]')].map((one) => one.textContent?.trim()),
    ).toEqual([texts.languages.name(chosen)]);
  });

  it("keeps the language and says why when the first screen's choice is refused", async () => {
    const current = settings({ revision: 4 });
    const { send } = settingsCore(current, {
      status: "rejected",
      error: { code: "invalid_argument", reason: "x" },
    });
    const chosen = LANGUAGES.find((language) => language !== current.language);
    if (chosen === undefined) throw new Error("only one language");
    const root = render(Journey, { journey: journey("folder"), settings: current, send });

    button(root, texts.languages.name(chosen)).click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe(texts.voice.refused.other);
    expect(
      [...root.querySelectorAll<HTMLButtonElement>('.language[aria-pressed="true"]')].map((one) => one.textContent?.trim()),
    ).toEqual([texts.languages.name(current.language)]);
  });

  it("mounts the folder step inside the frame, on the core's folder", () => {
    const root = render(Journey, {
      journey: {
        ...journey("folder"),
        modelsFolder: {
          folder: "/data/Jarvis/models",
          disk: "/",
          freeBytes: 50_000_000_000,
          neededBytes: 14_074_000_992,
          changeable: true,
          lighterModel: false,
        },
      },
      pickFolder: async () => null,
    });

    expect(find(root, "h1").textContent).toBe("Le dossier");
    expect(root.textContent).toContain("Choisis où Jarvis range ses modèles d'IA.");
    expect(root.textContent).toContain("/data/Jarvis/models");
  });

  it("shows the card, the processor and the memory, each with its figures", () => {
    const root = render(Journey, { journey: machineStep(machine()) });

    const parts = [...root.querySelectorAll(".part")].map((part) => [
      part.querySelector(".title")?.textContent,
      part.querySelector(".help")?.textContent ?? null,
      part.querySelector(".detail")?.textContent ?? null,
      [...part.querySelectorAll(".figure")].map((figure) => figure.textContent),
    ]);
    expect(parts).toEqual([
      ["Carte graphique", "NVIDIA GeForce RTX 5080", "Pilote 580.65.06", ["16 Go de mémoire vidéo"]],
      ["Processeur", "AMD Ryzen 9 9950X", null, ["16 cœurs", "32 fils"]],
      ["Mémoire vive", null, null, ["64 Go"]],
    ]);
    expect(root.querySelectorAll(".advice")).toHaveLength(0);
  });

  it("draws nothing of a processor or a memory the system did not give", () => {
    const root = render(Journey, { journey: machineStep(machine({ processor: null, memoryTotalMib: null })) });

    expect([...root.querySelectorAll(".part .title")].map((label) => label.textContent)).toEqual([
      "Carte graphique",
    ]);
  });

  it("sends the choice to the next step without a graphics card", () => {
    const root = render(Journey, { journey: machineStep(machine({ card: null })) });

    expect([...root.querySelectorAll(".part .title")].map((label) => label.textContent)).toEqual([
      "Processeur",
      "Mémoire vive",
    ]);
    expect(find(root, ".advice").textContent).toBe(
      "Aucune carte graphique compatible trouvée : les réponses seront plus lentes.",
    );
  });

  it("says a memory it could not read and sends the choice to the next step", () => {
    const card = { name: "NVIDIA GeForce RTX 5080", backend: "cuda" as const, vramTotalMib: null, vramFreeMib: null, driverVersion: null };
    const root = render(Journey, { journey: machineStep(machine({ card })) });

    expect(find(root, ".part.card .help").textContent).toBe("NVIDIA GeForce RTX 5080");
    expect(root.querySelector(".part.card .figure")).toBeNull();
    expect(root.querySelector(".part.card .detail")).toBeNull();
    expect(find(root, ".advice").textContent).toBe(
      "Jarvis n'a pas pu lire la mémoire vidéo : choisis ton modèle toi-même.",
    );
  });

  it("says what follows when the memory is below the smallest model", () => {
    const root = render(Journey, { journey: machineStep(machine({ belowSmallestTier: true })) });

    expect(find(root, ".advice").textContent).toBe("Ta carte est un peu juste : les réponses seront plus lentes.");
  });

  it("says the driver version the core reports as the minimum", () => {
    const root = render(
      Journey,
      { journey: machineStep(machine({ driverTooOld: true, driverMinimum: 600 })) },
    );

    expect(find(root, ".advice").textContent).toBe(
      "Mets à jour ton pilote NVIDIA (version 600 ou plus), puis relance Jarvis.",
    );
  });

  it("waits for the core before showing the machine", () => {
    const root = render(Journey, { journey: machineStep(null) });

    expect(find(root, ".reading").textContent).toBe("Lecture de ta machine…");
    expect(root.querySelectorAll(".advice")).toHaveLength(0);
  });

  it("draws the rail from the list the core sends, with the current step", () => {
    const root = render(Journey, { journey: journey("voice") });

    const labels = [...root.querySelectorAll("nav .step")].map((one) => one.textContent?.trim());
    expect(labels).toEqual([
      "Le dossier",
      "Bienvenue",
      "La machine",
      "Le modèle",
      "Langue et voix",
      "Le micro",
      "Le téléchargement",
      "Prêt",
    ]);
    expect(find(root, '[aria-current="step"]').textContent).toContain("Langue et voix");
    expect(find(root, "h1").textContent).toBe("Langue et voix");
    expect(root.textContent).toContain("Choisis la langue et la voix de Jarvis.");
  });

  it("mounts the language and voice step inside the frame, on the core's settings", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "voice.list") {
        return {
          status: "voices",
          voices: [
            { id: "estelle", lang: "fr", name: "Estelle", installed: true },
            { id: "azelma", lang: "en", name: "Azelma", installed: true },
          ],
        };
      }
      return { status: "accepted" };
    };
    const root = render(Journey, {
      journey: journey("voice"),
      settings: settings({ revision: 4 }),
      send,
    });
    await settled();

    expect(find(root, "h1").textContent).toBe("Langue et voix");
    expect(root.textContent).toContain(texts.journey.voiceStep.language);
    expect(root.textContent).toContain(texts.journey.voiceStep.voice);
    expect(root.textContent).toContain("Estelle");
    expect(sent).toEqual([{ type: "voice.list" }]);
  });

  it("places the focus on the title, and moves it to each new step's title", () => {
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(JourneyFixture, { target, props: { journey: journey("welcome") } });
    flushSync();

    expect(find(target, "h1").textContent).toBe("Bienvenue");
    expect(document.activeElement).toBe(find(target, "h1"));
    expect(find(target, '.visually-hidden[role="status"]').textContent).toBe("Étape 2 sur 8 : Bienvenue");

    const shown = fixture as unknown as { show: (next: OnboardingState) => void };
    shown.show(journey("machine"));
    flushSync();

    expect(find(target, "h1").textContent).toBe("La machine");
    expect(document.activeElement).toBe(find(target, "h1"));
    expect(find(target, '.visually-hidden[role="status"]').textContent).toBe("Étape 3 sur 8 : La machine");
    void unmount(fixture);
  });

  it("asks the core to go forward or back, one step at a time", async () => {
    const { sent, send } = sink();
    const root = render(Journey, { journey: journey("model"), send, pick: async () => null });

    button(root, "Suivant").click();
    await settled();
    button(root, "Précédent").click();
    await settled();

    expect(sent).toEqual([
      { type: "profile.list" },
      { type: "onboarding.go", step: "voice" },
      { type: "onboarding.go", step: "machine" },
    ]);
  });

  it("writes the profile the card proposes when the model step is left unchanged", async () => {
    const { sent, send } = sink();
    const root = render(Journey, { journey: onCard("model"), profile: "8gb", send });

    button(root, "Suivant").click();
    await settled();

    expect(sent).toEqual([
      { type: "profile.list" },
      { type: "profile.select", profile: "16gb" },
      { type: "onboarding.go", step: "voice" },
    ]);
  });

  it("writes the model the user picked, not the proposed one", async () => {
    const { sent, send } = sink();
    const root = render(Journey, { journey: onCard("model"), profile: "8gb", send });
    await settled();

    find<HTMLInputElement>(root, 'input[value="4gb"]').click();
    flushSync();
    button(root, "Suivant").click();
    await settled();

    expect(sent).toContainEqual({ type: "profile.select", profile: "4gb" });
    expect(sent).not.toContainEqual({ type: "profile.select", profile: "16gb" });
  });

  it("mounts the model step inside the frame, on the core's catalogue", async () => {
    const { send } = sink();
    const root = render(Journey, { journey: onCard("model"), send });
    await settled();

    expect(find(root, "h1").textContent).toBe("Le modèle");
    expect(root.textContent).toContain("Qwen3.8-27B");
    expect(root.textContent).toContain(texts.journey.modelStep.proposed);
    expect(root.textContent).toContain(texts.journey.modelStep.tooBig(32, "16 Go"));
  });

  it("writes the active profile when the card was not read", async () => {
    const { sent, send } = sink();
    const root = render(Journey, { journey: journey("model"), profile: "8gb", send });

    button(root, "Suivant").click();
    await settled();

    expect(sent).toEqual([
      { type: "profile.list" },
      { type: "profile.select", profile: "8gb" },
      { type: "onboarding.go", step: "voice" },
    ]);
  });

  it("stays on the model step when the preselected profile cannot be written", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "profile.list") {
        return { status: "profiles", profiles: [], active: "8gb" };
      }
      if (command.type === "profile.select") {
        return { status: "rejected", error: { code: "invalid_argument", reason: "read only" } };
      }
      return { status: "accepted" };
    };
    const root = render(Journey, { journey: journey("model"), profile: "8gb", send });

    button(root, "Suivant").click();
    await settled();

    expect(sent).toEqual([
      { type: "profile.list" },
      { type: "profile.select", profile: "8gb" },
    ]);
    expect(find(root, '[role="alert"]').textContent).toBe(texts.journey.profileRefused);
  });

  it("returns to any step already done from the rail", async () => {
    const { sent, send } = sink();
    const root = render(Journey, { journey: journey("voice"), send });

    const railButtons = [...root.querySelectorAll("nav button")].map((one) => one.textContent?.trim());
    expect(railButtons).toEqual(["Le dossier", "Bienvenue", "La machine", "Le modèle"]);

    button(root, "Le modèle").click();
    await settled();
    expect(sent).toEqual([{ type: "onboarding.go", step: "model" }]);
  });

  it("leaves Précédent, Suivant and the rail as native buttons, so Tab reaches and Enter presses them", async () => {
    // happy-dom implements neither Tab nor a button's Enter activation; the
    // webview does it for a native button. This checks what makes that work:
    // each control is a focusable `<button type="button">`, and the press it
    // receives sends its move. The title is where Tab starts, not a stop.
    const { sent, send } = sink();
    const root = render(Journey, { journey: journey("model"), send, pick: async () => null });
    expect(find(root, "h1").tabIndex).toBe(-1);

    const controls = [...root.querySelectorAll("button")] as HTMLButtonElement[];
    expect(controls.map((one) => one.textContent?.trim())).toEqual([
      "Le dossier",
      "Bienvenue",
      "La machine",
      "Utiliser ton propre modèle",
      "Précédent",
      "Suivant",
    ]);
    for (const control of controls) {
      expect(control.tagName).toBe("BUTTON");
      expect(control.getAttribute("type")).toBe("button");
      expect(control.tabIndex).toBe(0);
      control.focus();
      expect(document.activeElement).toBe(control);
      control.click();
      await settled();
    }

    expect(sent).toEqual([
      { type: "profile.list" },
      { type: "onboarding.go", step: "folder" },
      { type: "onboarding.go", step: "welcome" },
      { type: "onboarding.go", step: "machine" },
      { type: "onboarding.go", step: "machine" },
      { type: "onboarding.go", step: "voice" },
    ]);
  });

  it("says why the core refused a step", async () => {
    const { send } = sink(refusal("voice"));
    const root = render(Journey, { journey: journey("model"), send });

    button(root, "Suivant").click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe(
      "Impossible d'aller à « Langue et voix » pour le moment.",
    );
  });

  it("says a refusal already shown in the language chosen afterwards", async () => {
    const { send } = sink(refusal("voice"));
    const root = render(Journey, { journey: journey("model"), send });
    button(root, "Suivant").click();
    await settled();
    const french = find(root, '[role="alert"]').textContent;

    setLanguage("en");
    flushSync();

    const english = find(root, '[role="alert"]').textContent;
    expect(english).toBe(texts.journey.refused(texts.journey.steps.voice));
    expect(english).not.toBe(french);
    setLanguage("fr");
  });

  it("says the disk has no room before any download", async () => {
    const { send } = sink({
      status: "rejected",
      error: { code: "models_folder_refused", reason: "disk_full" },
    });
    const root = render(Journey, { journey: journey("folder"), send });

    button(root, "Suivant").click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe(texts.journey.folderStep.noRoom);
  });

  it("says the chosen model no longer has room", async () => {
    const { send } = sink({
      status: "rejected",
      error: { code: "models_folder_refused", reason: "disk_full" },
    });
    const root = render(Journey, { journey: journey("model"), send });

    button(root, "Suivant").click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe(texts.journey.modelStep.chosenNoRoom);
  });

  it("waits for the models before leaving the download step", () => {
    const running = render(Journey, { journey: journey("download"), install: downloading() });
    expect(button(running, "Suivant").disabled).toBe(true);

    const ready = render(Journey, {
      journey: journey("download"),
      install: install("ready", [item("language", { state: "ready" })]),
    });
    expect(button(ready, "Suivant").disabled).toBe(false);
  });

  it("draws the download step inside the frame, with its pause and a failed model's retry", async () => {
    const { sent, send } = sink();
    const root = render(Journey, {
      journey: journey("download"),
      install: install("failed", [
        item("language", { state: "failed", failure: "server" }, 7_400_000_000, 11_600_000_000),
        item("listening", { state: "ready" }, 10, 10),
      ]),
      send,
    });

    expect(find(root, "h1").textContent).toBe("Le téléchargement");
    expect(root.textContent).toContain("7,4 Go sur 11,6 Go");
    expect(find(root, '[role="alert"]').textContent).toBe("Le serveur ne répond pas : vérifie ta connexion.");
    expect(button(root, "Suivant").disabled).toBe(true);

    button(root, "Réessayer").click();
    await settled();
    expect(sent).toEqual([{ type: "models.download" }]);
  });

  it("has nothing after the last step, nor before the first", () => {
    const first = render(Journey, { journey: journey("folder") });
    expect(button(first, "Précédent").disabled).toBe(true);
    const last = render(Journey, {
      journey: journey("ready"),
      install: install("ready", [item("language", { state: "ready" })]),
    });
    expect(() => button(last, "Suivant")).toThrow("nothing says Suivant");
    expect(button(last, "Terminer").disabled).toBe(false);
  });

  it("ends the journey with onboarding.finish from its last step", async () => {
    const { sent, send } = sink();
    const root = render(Journey, {
      journey: journey("ready"),
      install: install("ready", [item("language", { state: "ready" })]),
      send,
    });

    button(root, "Terminer").click();
    await settled();

    // The step reads the start with the computer when it opens.
    expect(sent).toEqual([{ type: "autostart.get" }, { type: "onboarding.finish" }]);
  });

  it("waits for the models before ending a first run, and never on a relaunch", () => {
    const running = render(Journey, {
      journey: journey("ready"),
      install: downloading(),
    });
    expect(button(running, "Terminer").disabled).toBe(true);

    const relaunched = render(Journey, {
      journey: journey("ready", true, true),
      install: downloading(),
    });
    expect(button(relaunched, "Terminer").disabled).toBe(false);
  });

  it("offers « Terminer » beside « Suivant » at every step of a relaunched journey", async () => {
    const { sent, send } = sink();
    const root = render(Journey, { journey: journey("welcome", true, true), send });

    // Not on the last step: both ways out are offered, « Suivant » first
    // in the row and « Terminer » ending the journey from here.
    expect(button(root, "Suivant")).not.toBeNull();
    button(root, "Terminer").click();
    await settled();

    expect(sent).toEqual([{ type: "onboarding.finish" }]);
  });

  it("offers no « Terminer » before the last step of a first run", () => {
    const root = render(Journey, { journey: journey("welcome"), install: downloading() });

    expect(button(root, "Suivant")).not.toBeNull();
    expect(() => button(root, "Terminer")).toThrow("nothing says Terminer");
  });

  it("marks a move in flight, and sends no second one", async () => {
    const sent: Command[] = [];
    let release: (outcome: CommandOutcome) => void = () => {};
    const send: Send = (command) => {
      sent.push(command);
      return new Promise((resolve) => (release = resolve));
    };
    const root = render(Journey, { journey: journey("welcome"), send });

    button(root, "Suivant").click();
    flushSync();
    expect(button(root, "Suivant").getAttribute("aria-disabled")).toBe("true");
    button(root, "Suivant").click();
    expect(sent).toHaveLength(1);

    release({ status: "accepted" });
    await settled();
    expect(button(root, "Suivant").getAttribute("aria-disabled")).toBe("false");
  });

  it("draws the microphone step inside the frame, and passes it until Jarvis hears its name", async () => {
    const { sent, send } = microphoneSink();
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(JourneyFixture, {
      target,
      props: { journey: journey("microphone"), send, level: 40 },
    });
    flushSync();
    await settled();

    expect(find(target, "h1").textContent).toBe("Le micro");
    expect(find(target, 'select[name="journey-microphone"]')).not.toBeNull();
    expect(find(target, '[role="meter"]').getAttribute("aria-valuenow")).toBe("40");
    expect(button(target, texts.journey.pass)).not.toBeNull();
    expect(target.textContent).toContain(texts.journey.microphone.waiting);

    const shown = fixture as unknown as { wake: (next: Since<WakeSource>) => void };
    shown.wake({ value: "wake_word", sinceMs: 5 });
    flushSync();
    expect(button(target, texts.journey.next)).not.toBeNull();
    expect(target.textContent).toContain(texts.journey.microphone.heard);

    button(target, texts.journey.next).click();
    await settled();
    expect(sent).toContainEqual({ type: "onboarding.go", step: "download" });
    void unmount(fixture);
  });

  it("carries the download bar under the steps at every step but the download's own", () => {
    for (const step of ["folder", "welcome", "model", "voice", "microphone", "ready"] as const) {
      const root = render(Journey, { journey: journey(step), install: downloading() });
      const bar = find(root, '.rail [role="progressbar"]');
      expect(bar.getAttribute("aria-valuetext"), step).toBe("58 %, 7,4 Go sur 12,7 Go");
      expect(bar.getAttribute("aria-valuenow"), step).toBe("58");
      expect(root.querySelector(".rail")?.textContent, step).toContain("Téléchargement");
    }

    // The download step's own progress is its content: no second bar.
    const download = render(Journey, { journey: journey("download"), install: downloading() });
    expect(download.querySelector('.rail [role="progressbar"]')).toBeNull();
    expect(download.querySelector('.content [role="progressbar"]')).not.toBeNull();

    const ready = render(Journey, {
      journey: journey("voice"),
      install: install("ready", [item("language", { state: "ready" })]),
    });
    expect(ready.querySelector('[role="progressbar"]')).toBeNull();
  });

  it("shows the time left the core estimates, and the pause in its place", () => {
    const running = render(Journey, { journey: journey("voice"), install: { ...downloading(), remainingMs: 120_000 } });
    expect(find(running, ".rail").textContent).toContain("environ 2 minutes");

    const paused = render(Journey, { journey: journey("voice"), install: { ...downloading(), phase: "paused" } });
    expect(find(paused, ".rail").textContent).toContain(texts.journey.download.paused);
  });

  it("says under the bar, on the microphone step, when Jarvis will hear his name", () => {
    const listening = install("running", [
      item("language", { state: "ready" }, 10, 10),
      item("listening", { state: "downloading" }, 300_000_000, 490_000_000),
    ]);
    const waiting = render(Journey, { journey: journey("microphone"), install: listening });
    expect(find(waiting, ".rail").textContent).toContain(texts.journey.download.wakeLater);

    const elsewhere = render(Journey, { journey: journey("voice"), install: listening });
    expect(elsewhere.textContent).not.toContain(texts.journey.download.wakeLater);

    const heard = render(Journey, { journey: journey("microphone"), install: downloading() });
    expect(heard.textContent).not.toContain(texts.journey.download.wakeLater);
  });

  it("shows the user's own shortcuts on the ready step, never a key written here", () => {
    // Keys nobody but this user has: the step reads what the core reports.
    const shortcuts: ShortcutStatus[] = [
      { action: "wake", keys: "Control+Shift+KeyQ", state: "active" },
      { action: "pause", keys: "Alt+Shift+Digit7", state: "active" },
      { action: "stop", keys: "Control+Shift+KeyK", state: "active" },
    ];
    const root = render(Journey, {
      journey: journey("ready"),
      install: install("ready", [item("language", { state: "ready" })]),
      shortcuts,
    });

    const rows = [...root.querySelectorAll(".shortcuts .row")].map((row) => ({
      action: row.querySelector(".title")?.textContent,
      keys: [...row.querySelectorAll(".kbds kbd")].map((key) => key.textContent),
      spoken: row.querySelector(".visually-hidden")?.textContent,
    }));
    expect(rows).toEqual([
      { action: "M'appeler", keys: ["Ctrl", "Maj", "Q"], spoken: "Raccourci : Ctrl + Maj + Q" },
      { action: "Me mettre en pause", keys: ["Alt", "Maj", "7"], spoken: "Raccourci : Alt + Maj + 7" },
      { action: "M'arrêter", keys: ["Ctrl", "Maj", "K"], spoken: "Raccourci : Ctrl + Maj + K" },
    ]);
    // The visible keys are decoration for a screen reader: it hears the
    // joined line above, never « CtrlShiftQ » run together.
    const visible = [...root.querySelectorAll(".shortcuts .kbds")];
    expect(visible.every((keys) => keys.getAttribute("aria-hidden") === "true")).toBe(true);
  });

  it("says on the ready step what an unavailable shortcut does, from the core", () => {
    const root = render(Journey, {
      journey: journey("ready"),
      install: install("ready", [item("language", { state: "ready" })]),
      shortcuts: [{ action: "wake", keys: "Control+Space", state: "unavailable" }],
    });

    expect(root.textContent).toContain(texts.listening.state.unavailable);
  });

  it("offers the start with the computer on the ready step, and sends the answer", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "autostart.get") return { status: "autostart", autostart: { enabled: false, ask: true } };
      if (command.type === "autostart.set") {
        return { status: "autostart", autostart: { enabled: command.enabled, ask: false } };
      }
      return { status: "accepted" };
    };
    const root = render(Journey, { journey: journey("ready"), send });
    await settled();

    find(root, 'input[role="switch"]').click();
    await settled();

    expect(sent).toContainEqual({ type: "autostart.set", enabled: true });
  });

  it("offers an example sentence to say on the ready step", () => {
    const root = render(Journey, {
      journey: journey("ready"),
      install: install("ready", [item("language", { state: "ready" })]),
      shortcuts: [],
    });

    expect(root.textContent).toContain(texts.journey.ready.exampleLabel);
    expect(root.textContent).toContain(texts.journey.ready.example);
    // No shortcut at all: the step says so instead of an empty list.
    expect(root.textContent).toContain(texts.journey.ready.none);
  });

  it("says the wake word was not tried once the microphone step was passed", () => {
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(JourneyFixture, { target, props: { journey: journey("microphone") } });
    flushSync();

    const shown = fixture as unknown as { show: (next: OnboardingState) => void };
    shown.show(journey("ready"));
    flushSync();

    expect(target.textContent).toContain(texts.journey.ready.notTested);
    void unmount(fixture);
  });

  it("keeps that line out once Jarvis heard its name", () => {
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(JourneyFixture, { target, props: { journey: journey("microphone") } });
    flushSync();

    const shown = fixture as unknown as { show: (next: OnboardingState) => void; wake: (next: Since<WakeSource>) => void };
    shown.wake({ value: "wake_word", sinceMs: 5 });
    flushSync();
    shown.show(journey("ready"));
    flushSync();

    expect(target.textContent).not.toContain(texts.journey.ready.notTested);
    void unmount(fixture);
  });

  it("keeps the progress bar still when the core asks for less motion", () => {
    const still = render(Journey, { journey: journey("voice"), install: downloading(), reducedMotion: true });
    expect(find(still, ".rail .track").classList.contains("still")).toBe(true);

    const moving = render(Journey, { journey: journey("voice"), install: downloading(), reducedMotion: false });
    expect(find(moving, ".rail .track").classList.contains("still")).toBe(false);

    const paused = render(Journey, { journey: journey("voice"), install: { ...downloading(), phase: "paused" } });
    expect(find(paused, ".rail .track").classList.contains("still")).toBe(true);
  });
});
