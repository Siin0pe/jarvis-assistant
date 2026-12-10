// @vitest-environment happy-dom
// The first-launch journey's frame (JAR-263, ADR-0072): the rail the core
// sends, Previous and Next, the title each step lands on and the announcement
// of the move, and the line of the language model's download.
import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandError } from "../protocol/CommandError";
import type { CommandOutcome } from "../protocol/CommandOutcome";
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
  "welcome",
  "machine",
  "model",
  "voice",
  "microphone",
  "download",
  "ready",
];

function journey(step: OnboardingStep, open = true, relaunched = false): OnboardingState {
  return { steps: STEPS, step, open, relaunched, machine: null, models: [], profileChosen: false };
}

/** The journey on a 16 GiB card, its catalogue proposed `16gb`. */
function onCard(step: OnboardingStep, profileChosen = false): OnboardingState {
  return {
    ...journey(step),
    profileChosen,
    machine: {
      card: {
        name: "NVIDIA GeForce RTX 5080",
        vramTotalMib: 16_303,
        vramFreeMib: 14_100,
        driverVersion: "580.65.06",
      },
      driverMinimum: 580,
      driverTooOld: false,
      proposedProfile: "16gb",
      belowSmallestTier: false,
    },
    models: [
      {
        profile: "4gb",
        name: "Qwen3.5-4B",
        downloadBytes: 3_413_361_504,
        vramMib: 4_301,
        cardGib: 4,
        strength: "toolUse",
        fits: true,
      },
      {
        profile: "16gb",
        name: "Qwen3.8-27B",
        downloadBytes: 14_074_000_992,
        vramMib: 14_848,
        cardGib: 16,
        strength: "largeDense",
        fits: true,
      },
      {
        profile: "32gb",
        name: "Qwen4-35B-A3B",
        downloadBytes: 33_512_032_704,
        vramMib: 21_709,
        cardGib: 32,
        strength: "mostCapable",
        fits: false,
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
      return { status: "audio_devices", devices: [{ id: "mic-a", name: "Micro interne", isDefault: true }] };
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
      vramTotalMib: 16_303,
      vramFreeMib: 15_279,
      driverVersion: "580.65.06",
    },
    driverMinimum: 580,
    driverTooOld: false,
    proposedProfile: "16gb",
    belowSmallestTier: false,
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
  it("speaks to the user in the second person, as the rest of the HUD", () => {
    for (const [step, lead] of Object.entries(texts.journey.leads)) {
      expect(lead, step).not.toMatch(/\b(vous|votre|vos)\b/i);
      expect(lead, step).not.toMatch(/\b(choisissez|dites|écoutez|écrivez)\b/i);
    }
    // « Le modèle »'s own words (JAR-265), the hints included.
    const model = texts.journey.modelStep;
    // The « Langue et voix » step's own words (JAR-266), the hints included.
    const voice = texts.journey.voiceStep;
    const words = [
      model.list,
      model.download("6,6 Go"),
      model.vram("6,7 Go"),
      model.proposed,
      model.tooBig(32),
      ...Object.values(model.strengths),
      model.bring,
      model.pickTitle,
      model.pickFilter,
      model.custom,
      model.customOnDisk,
      model.notGguf("notes.txt"),
      model.unreadable,
      model.failed,
      model.retry,
      model.checking,
      model.refused,
      voice.language,
      voice.voice,
      voice.test,
      voice.notDownloaded("Estelle"),
      voice.absentVoice("Estelle"),
      voice.noVoice,
      voice.loading,
      voice.failed,
      voice.retry,
    ];
    for (const text of words) {
      expect(text).not.toMatch(/\b(vous|votre|vos)\b/i);
      expect(text).not.toMatch(/\b(choisissez|dites|écoutez|écrivez)\b/i);
    }
  });

  it("says what Jarvis does and what stays on the computer, in the second person", () => {
    const root = render(Journey, { journey: journey("welcome") });

    expect(root.textContent).toContain(
      "Jarvis écoute ta voix, comprend ta demande et répond, à l'écrit comme à l'oral, avec un modèle qui tourne sur cet ordinateur. Il peut aussi agir sur ton ordinateur, avec ton accord.",
    );
    expect(root.textContent).toContain(
      "Tout ce que tu dis, tes conversations et ce que Jarvis retient restent ici. Seules la recherche web, la mise à jour, le mail et l'agenda passent par internet.",
    );
    expect(root.textContent).not.toMatch(/\b(vous|votre|vos)\b/i);
  });

  it("keeps the machine step in the second person too", () => {
    const advice = Object.values(texts.journey.machine.advice).map((one) =>
      typeof one === "function" ? one(580) : one,
    );
    const words = [
      texts.journey.machine.reading,
      texts.journey.machine.unknown,
      ...Object.values(texts.journey.machine.facts),
      ...advice,
    ];
    for (const text of words) expect(text).not.toMatch(/\b(vous|votre|vos)\b/i);
  });

  it("shows the card, its memory and the driver the core found", () => {
    const root = render(Journey, { journey: machineStep(machine()) });

    const labels = [...root.querySelectorAll("dt")].map((one) => one.textContent?.trim());
    const values = [...root.querySelectorAll("dd")].map((one) => one.textContent?.trim());
    expect(labels).toEqual(["Carte graphique", "Mémoire vidéo", "Pilote"]);
    expect(values).toEqual(["NVIDIA GeForce RTX 5080", "16 Go", "580.65.06"]);
    expect(root.querySelectorAll(".advice")).toHaveLength(0);
  });

  it("says what to do without an NVIDIA card", () => {
    const root = render(Journey, { journey: machineStep(machine({ card: null })) });

    expect(root.querySelector("dl")).toBeNull();
    expect(find(root, ".advice").textContent).toBe(
      "Aucune carte NVIDIA détectée : Jarvis tournera sur le processeur, plus lentement. Pour en profiter pleinement, installe une carte NVIDIA, puis relance Jarvis.",
    );
  });

  it("says what to do when the memory is below the smallest model", () => {
    const root = render(Journey, { journey: machineStep(machine({ belowSmallestTier: true })) });

    expect(find(root, ".advice").textContent).toBe(
      "La mémoire vidéo de ta carte est sous le plus petit modèle : il tournera en partie sur le processeur, plus lentement. Tu peux continuer ainsi, ou utiliser une carte avec plus de mémoire.",
    );
  });

  it("says the driver version the core reports as the minimum", () => {
    const root = render(
      Journey,
      { journey: machineStep(machine({ driverTooOld: true, driverMinimum: 600 })) },
    );

    expect(find(root, ".advice").textContent).toBe(
      "Ton pilote NVIDIA est trop ancien : la version 600 ou plus récente est nécessaire. Mets-le à jour, puis relance Jarvis.",
    );
  });

  it("waits for the core before showing the machine", () => {
    const root = render(Journey, { journey: machineStep(null) });

    expect(find(root, ".reading").textContent).toBe("Lecture de ta machine…");
    expect(root.querySelector("dl")).toBeNull();
  });

  it("draws the rail from the list the core sends, with the current step", () => {
    const root = render(Journey, { journey: journey("voice") });

    const labels = [...root.querySelectorAll("nav .step")].map((one) => one.textContent?.trim());
    expect(labels).toEqual([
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
    expect(root.textContent).toContain("Choisis la langue de Jarvis");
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
    expect(find(target, '.visually-hidden[role="status"]').textContent).toBe("Étape 1 sur 7 : Bienvenue");

    const shown = fixture as unknown as { show: (next: OnboardingState) => void };
    shown.show(journey("machine"));
    flushSync();

    expect(find(target, "h1").textContent).toBe("La machine");
    expect(document.activeElement).toBe(find(target, "h1"));
    expect(find(target, '.visually-hidden[role="status"]').textContent).toBe("Étape 2 sur 7 : La machine");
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
    expect(root.textContent).toContain(texts.journey.modelStep.tooBig(32));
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
    expect(railButtons).toEqual(["Bienvenue", "La machine", "Le modèle"]);
    expect(root.querySelector("nav button")?.textContent).not.toContain("Le micro");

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
      "Bienvenue",
      "La machine",
      "Apporter mon modèle",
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
        item("language", { state: "failed", reason: "no byte received for 60 s" }, 7_400_000_000, 11_600_000_000),
        item("listening", { state: "ready" }, 10, 10),
      ]),
      send,
    });

    expect(find(root, "h1").textContent).toBe("Le téléchargement");
    expect(root.textContent).toContain("7,4 Go sur 11,6 Go");
    expect(find(root, '[role="alert"]').textContent).toContain("no byte received for 60 s");
    expect(button(root, "Suivant").disabled).toBe(true);

    button(root, "Réessayer").click();
    await settled();
    expect(sent).toEqual([{ type: "models.download" }]);
  });

  it("has nothing after the last step, nor before the first", () => {
    const first = render(Journey, { journey: journey("welcome") });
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

    expect(sent).toEqual([{ type: "onboarding.finish" }]);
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
    expect(find(target, "#journey-microphone")).not.toBeNull();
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

  it("carries the language model's line on the steps after the choice, and follows models.state", () => {
    const voice = render(Journey, { journey: journey("voice"), install: downloading() });
    const bar = find(voice, '[role="progressbar"]');
    expect(bar.getAttribute("aria-valuetext")).toBe("7,4 Go sur 12,7 Go");
    expect(bar.getAttribute("aria-valuenow")).toBe("58");
    expect(voice.textContent).toContain("Modèle de langage");

    const microphone = render(Journey, { journey: journey("microphone"), install: downloading() });
    expect(microphone.querySelector('[role="progressbar"]')).not.toBeNull();

    // Before the choice, and on the download step, no line in the rail: the
    // step's own progress bar is its content, not the discreet line.
    expect(render(Journey, { journey: journey("welcome"), install: downloading() }).querySelector('[role="progressbar"]')).toBeNull();
    const download = render(Journey, { journey: journey("download"), install: downloading() });
    expect(download.querySelector('.rail [role="progressbar"]')).toBeNull();
    expect(download.querySelector('.content [role="progressbar"]')).not.toBeNull();

    const ready = render(Journey, {
      journey: journey("voice"),
      install: install("ready", [item("language", { state: "ready" })]),
    });
    expect(ready.querySelector('[role="progressbar"]')).toBeNull();
    expect(ready.textContent).toContain("Prêt");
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
      action: row.querySelector(".action")?.textContent,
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
    expect(root.textContent).not.toContain("Espace");
  });

  it("says on the ready step what an unavailable shortcut does, from the core", () => {
    const root = render(Journey, {
      journey: journey("ready"),
      install: install("ready", [item("language", { state: "ready" })]),
      shortcuts: [{ action: "wake", keys: "Control+Space", state: "unavailable" }],
    });

    expect(root.textContent).toContain(texts.listening.state.unavailable);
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
    expect(find(still, ".fill").classList.contains("still")).toBe(true);

    const moving = render(Journey, { journey: journey("voice"), install: downloading(), reducedMotion: false });
    expect(find(moving, ".fill").classList.contains("still")).toBe(false);
  });
});
