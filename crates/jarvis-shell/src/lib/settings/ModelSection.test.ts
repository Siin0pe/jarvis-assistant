// @vitest-environment happy-dom
// The model section against a fake core: the list, an installed model switch,
// a catalogue download (checking, bytes, percent, time left, pause, resume,
// failure and retry), model loading, server failure, and core refusals.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Event } from "../protocol/Event";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { Lang } from "../protocol/Lang";
import type { ModelFailure } from "../protocol/ModelFailure";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import type { ModelProfile } from "../protocol/ModelProfile";
import { HudStore } from "../stores/hud.svelte";
import { find, render } from "../ui/test/mount";
import ModelSection from "./ModelSection.svelte";

const manualProfile = (name: string, model: string): ModelProfile => ({
  name,
  origin: { kind: "manual" },
  baseUrl: "http://127.0.0.1:8080",
  model,
  mmproj: null,
  ctxSize: 32768,
  local: true,
});

const catalogueProfile = (name: string, modelId: string, mmprojId?: string): ModelProfile => ({
  name,
  origin: mmprojId === undefined ? { kind: "catalogue", modelId } : { kind: "catalogue", modelId, mmprojId },
  baseUrl: "http://127.0.0.1:8080",
  model: `${modelId}.gguf`,
  mmproj: mmprojId === undefined ? null : `${mmprojId}.gguf`,
  ctxSize: 32768,
  local: true,
});

const item = (
  modelId: string,
  part: ModelPart,
  status: ModelItemStatus,
  doneBytes = 0,
  totalBytes = 100,
  lang: Lang | null = null,
): ModelItem => ({ modelId, part, lang, status, doneBytes, totalBytes });

const install = (
  phase: InstallPhase,
  items: ModelItem[],
  remainingMs: number | null = null,
  error: ModelFailure | null = null,
): ModelInstall => ({
  phase,
  items,
  doneBytes: items.reduce((sum, one) => sum + one.doneBytes, 0),
  totalBytes: items.reduce((sum, one) => sum + one.totalBytes, 0),
  remainingMs,
  error,
});

const MANUAL_LIST: CommandOutcome = {
  status: "profiles",
  profiles: [manualProfile("standard", "big.gguf"), manualProfile("light", "small.gguf")],
  active: "standard",
};

const CATALOGUE_LIST: CommandOutcome = {
  status: "profiles",
  profiles: [
    catalogueProfile("8gb", "qwen-9b-q4"),
    catalogueProfile("12gb", "qwen-9b-q8", "qwen-9b-vision"),
  ],
  active: "8gb",
};

/** A core that answers `profile.list` with `list` and other commands with `reply`. */
function core(
  reply: CommandOutcome | Error = { status: "accepted" },
  list: CommandOutcome = MANUAL_LIST,
): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "profile.list") return list;
    if (reply instanceof Error) throw reply;
    return reply;
  });
  return { send, sent };
}

/** Lets the fake core answer, then draws. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function publisher(store: HudStore): (event: Event) => void {
  let seq = 0;
  return (event) => {
    seq += 1;
    store.receive({ seq, tsMs: seq, turnId: null, event });
    flushSync();
  };
}

function radios(root: HTMLElement): Record<string, boolean> {
  return Object.fromEntries([...root.querySelectorAll<HTMLInputElement>("input[type=radio]")].map((r) => [r.value, r.checked]));
}

/** The card's badge text, or `""` without one. */
function badge(root: HTMLElement, value: string): string {
  return find(root, `input[value="${value}"]`).closest("label")?.querySelector(".aside")?.textContent?.trim() ?? "";
}

/** The card's wrapper (radio card + its detail block). */
function choice(root: HTMLElement, value: string): HTMLElement {
  const el = find(root, `input[value="${value}"]`).closest(".choice");
  if (!(el instanceof HTMLElement)) throw new Error(`no choice wrapper for ${value}`);
  return el;
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (!found) throw new Error(`nothing says ${label}`);
  return found;
}

describe("ModelSection", () => {
  it("lists the profiles as radio cards, the active one checked and badged when the server answers", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    publish({ type: "model.health", health: { state: "ready" } });
    const root = render(ModelSection, { hud: store.state, send: core().send });
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", ""]);
    expect(find(root, "fieldset").textContent).toContain("small");
  });

  it("switches an already-installed model directly to loading, then moves Actif once ready", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    publish({ type: "model.health", health: { state: "ready" } });
    const { send, sent } = core();
    const root = render(ModelSection, { hud: store.state, send });
    await settle();

    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "profile.select", profile: "light" });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", "En cours"]);

    publish({ type: "model.health", health: { state: "starting" } });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["", "En cours"]);
    expect(choice(root, "light").textContent).toContain("Chargement du modèle…");
    expect(choice(root, "light").querySelector("[role=progressbar]")).not.toBeNull();
    // Distinct from download: no pause button or download rows.
    expect(choice(root, "light").textContent).not.toContain("Mettre en pause");

    publish({ type: "model.health", health: { state: "ready" } });
    publish({ type: "profile.changed", profile: "light" });
    expect(radios(root)).toEqual({ standard: false, light: true });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["", "Actif"]);
    expect(root.textContent).not.toContain("Chargement du modèle…");
  });

  it("ends the wait when a switch fails and the core starts the previous profile again", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core().send });
    await settle();
    publish({ type: "model.health", health: { state: "ready" } });
    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(badge(root, "light")).toBe("En cours");

    // `ProfileManager::switch` on failure: a restart, back on the previous
    // profile, and a notice; no `profile.changed`.
    publish({ type: "model.health", health: { state: "starting" } });
    expect(badge(root, "light")).toBe("En cours");
    publish({ type: "model.health", health: { state: "ready" } });
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", ""]);
  });

  it("shows checking, download progress, pause, resume, loading and finally Actif for a missing catalogue model", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const { send, sent } = core({ status: "accepted" }, CATALOGUE_LIST);
    publish({ type: "model.health", health: { state: "ready" } });
    publish({
      type: "models.state",
      install: install("ready", [
        item("qwen-9b-q4", "language", { state: "ready" }, 6_600_000_000, 6_600_000_000),
        item("voice-fr", "voice", { state: "ready" }, 500_000_000, 500_000_000, "fr"),
      ]),
    });

    const root = render(ModelSection, { hud: store.state, send });
    await settle();
    expect([badge(root, "8gb"), badge(root, "12gb")]).toEqual(["Actif", ""]);

    // Choosing `12gb`: `adopt` publishes `profile.changed` immediately while
    // `models.state` still holds `8gb` and the old server is still `ready`.
    find<HTMLInputElement>(root, 'input[value="12gb"]').click();
    await settle();
    publish({ type: "profile.changed", profile: "12gb" });
    expect([badge(root, "8gb"), badge(root, "12gb")]).toEqual(["", "En cours"]);
    expect(choice(root, "12gb").textContent).toContain("Vérification…");

    // `recheck` clears the list before reading the disk: still « Vérification… », never « Actif ».
    publish({ type: "models.state", install: install("checking", []) });
    expect(badge(root, "12gb")).toBe("En cours");
    expect(choice(root, "12gb").textContent).toContain("Vérification…");

    // Download starts: totals cover `12gb`'s model + vision only (voice excluded).
    publish({
      type: "models.state",
      install: install(
        "running",
        [
          item("qwen-9b-q8", "language", { state: "downloading" }, 4_200_000_000, 18_000_000_000),
          item("qwen-9b-vision", "vision", { state: "waiting" }, 0, 1_200_000_000),
          item("voice-fr", "voice", { state: "ready" }, 500_000_000, 500_000_000, "fr"),
        ],
        180_000,
      ),
    });
    const card12 = choice(root, "12gb");
    expect(badge(root, "12gb")).toBe("En cours");
    expect(card12.textContent).toContain("4,2 Go sur 19,2 Go");
    expect(card12.textContent).toContain("21 %");
    expect(card12.textContent).toContain("environ 3 minutes");
    expect(card12.textContent).toContain("Modèle de langage");
    expect(card12.textContent).toContain("Vision (pour regarder l'écran)");
    expect(card12.textContent).not.toContain("Voix française");
    expect(find(card12, '[role="progressbar"]').getAttribute("aria-valuenow")).toBe("22");

    // Pause sends `models.pause`.
    button(card12, "Mettre en pause").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "models.pause" });

    // Paused state stops the bar and offers « Reprendre ».
    publish({
      type: "models.state",
      install: install("paused", [
        item("qwen-9b-q8", "language", { state: "waiting" }, 4_200_000_000, 18_000_000_000),
        item("qwen-9b-vision", "vision", { state: "waiting" }, 0, 1_200_000_000),
      ]),
    });
    expect(badge(root, "12gb")).toBe("En attente");
    expect(choice(root, "12gb").textContent).toContain("Téléchargement en pause");
    expect(find(choice(root, "12gb"), ".track").classList.contains("still")).toBe(true);

    // Resume sends `models.download`.
    button(choice(root, "12gb"), "Reprendre").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "models.download" });

    // Files finish downloading while the old server still reports `ready`:
    // never flashes « Actif », shows « Chargement du modèle… ».
    publish({
      type: "models.state",
      install: install("ready", [
        item("qwen-9b-q8", "language", { state: "ready" }, 18_000_000_000, 18_000_000_000),
        item("qwen-9b-vision", "vision", { state: "ready" }, 1_200_000_000, 1_200_000_000),
      ]),
    });
    expect(badge(root, "12gb")).toBe("En cours");
    expect(choice(root, "12gb").textContent).toContain("Chargement du modèle…");

    // Server starts loading the new model: distinct from download.
    publish({ type: "model.health", health: { state: "starting" } });
    expect(badge(root, "12gb")).toBe("En cours");
    expect(choice(root, "12gb").textContent).toContain("Chargement du modèle…");
    expect(choice(root, "12gb").textContent).not.toContain("Mettre en pause");

    // Server answers: « Actif » appears and the transient block disappears.
    publish({ type: "model.health", health: { state: "ready" } });
    expect(badge(root, "12gb")).toBe("Actif");
    expect(choice(root, "12gb").querySelector(".detail")).toBeNull();
  });

  it("shows Actif when one batch holds the end of the download and the whole restart", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();
    const vision = item("qwen-9b-vision", "vision", { state: "ready" });
    publish({ type: "model.health", health: { state: "ready" } });
    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install("running", [item("qwen-9b-q8", "language", { state: "downloading" }), vision]),
    });

    // As the feed applies a batch: no effect runs between two events.
    const batch: Event[] = [
      { type: "models.state", install: install("ready", [item("qwen-9b-q8", "language", { state: "ready" }), vision]) },
      { type: "model.health", health: { state: "starting" } },
      { type: "model.health", health: { state: "ready" } },
    ];
    batch.forEach((event, n) => store.receive({ seq: 100 + n, tsMs: 100 + n, turnId: null, event }));
    flushSync();
    expect(badge(root, "12gb")).toBe("Actif");
  });

  it("shows Actif when the download ends during a restart already under way", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();
    publish({ type: "model.health", health: { state: "ready" } });
    publish({
      type: "models.state",
      install: install("running", [item("qwen-9b-q4", "language", { state: "downloading" })]),
    });

    // « Lecture de l'écran » restarts the server; the core starts no second one.
    publish({ type: "model.health", health: { state: "starting" } });
    publish({ type: "models.state", install: install("ready", [item("qwen-9b-q4", "language", { state: "ready" })]) });
    expect(choice(root, "8gb").textContent).toContain("Chargement du modèle…");
    publish({ type: "model.health", health: { state: "ready" } });
    expect(badge(root, "8gb")).toBe("Actif");
  });

  it("keeps loading after a failed health check of the old server, until the restart", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();
    publish({ type: "model.health", health: { state: "ready" } });
    publish({
      type: "models.state",
      install: install("running", [item("qwen-9b-q4", "language", { state: "downloading" })]),
    });
    publish({ type: "models.state", install: install("ready", [item("qwen-9b-q4", "language", { state: "ready" })]) });

    publish({ type: "model.health", health: { state: "degraded", reason: "timeout" } });
    publish({ type: "model.health", health: { state: "ready" } });
    expect(badge(root, "8gb")).toBe("En cours");
  });

  it("silences time left while another model is also downloading or waiting", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();

    publish({ type: "model.health", health: { state: "ready" } });
    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install(
        "running",
        [
          item("qwen-9b-q8", "language", { state: "downloading" }, 4_200_000_000, 18_000_000_000),
          item("qwen-9b-vision", "vision", { state: "ready" }, 1_200_000_000, 1_200_000_000),
          item("voice-fr", "voice", { state: "waiting" }, 0, 500_000_000, "fr"),
        ],
        240_000,
      ),
    });

    const card12 = choice(root, "12gb");
    expect(card12.textContent).toContain("5,4 Go sur 19,2 Go");
    expect(card12.textContent).not.toContain("environ");
  });

  it("shows a download failure with its reason and retries via models.download", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const { send, sent } = core({ status: "accepted" }, CATALOGUE_LIST);
    const root = render(ModelSection, { hud: store.state, send });
    await settle();

    publish({ type: "model.health", health: { state: "ready" } });
    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install("failed", [
        item("qwen-9b-q8", "language", { state: "failed", failure: "server" }, 4_200_000_000, 18_000_000_000),
        item("qwen-9b-vision", "vision", { state: "ready" }, 1_200_000_000, 1_200_000_000),
      ]),
    });

    const card12 = choice(root, "12gb");
    expect(badge(root, "12gb")).toBe("Erreur");
    expect(card12.textContent).toContain("Le serveur ne répond pas : vérifie ta connexion.");
    button(card12, "Réessayer").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "models.download" });
  });

  it("shows an unreadable models folder failure with a retry button", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const { send, sent } = core({ status: "accepted" }, CATALOGUE_LIST);
    const root = render(ModelSection, { hud: store.state, send });
    await settle();

    publish({ type: "profile.changed", profile: "12gb" });
    publish({ type: "models.state", install: install("failed", [], null, "folder") });

    const card12 = choice(root, "12gb");
    expect(badge(root, "12gb")).toBe("Erreur");
    expect(card12.textContent).toContain("Jarvis ne peut pas écrire dans le dossier des modèles.");
    button(card12, "Réessayer").click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "models.download" });
  });

  it("reports a downloaded model whose server fails to start on its card", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();

    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install("ready", [
        item("qwen-9b-q8", "language", { state: "ready" }, 18_000_000_000, 18_000_000_000),
        item("qwen-9b-vision", "vision", { state: "ready" }, 1_200_000_000, 1_200_000_000),
      ]),
    });
    publish({ type: "model.health", health: { state: "stopped" } });

    expect(badge(root, "12gb")).toBe("Erreur");
    expect(choice(root, "12gb").textContent).toContain("Le modèle est arrêté.");

    publish({ type: "model.health", health: { state: "down", reason: "oom" } });
    expect(badge(root, "12gb")).toBe("Erreur");
    expect(choice(root, "12gb").textContent).toContain("Le modèle ne répond plus");
  });

  it("does not wait for a restart after a folder error whose files were installed all along", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();
    publish({ type: "model.health", health: { state: "ready" } });
    publish({ type: "models.state", install: install("failed", [], null, "folder") });
    expect(badge(root, "8gb")).toBe("Erreur");

    publish({
      type: "models.state",
      install: install("ready", [item("qwen-9b-q4", "language", { state: "ready" }, 100, 100)]),
    });
    expect(badge(root, "8gb")).toBe("Actif");
  });

  it("keeps the bar still and says « En attente » while only another model downloads", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();
    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install("running", [
        item("qwen-9b-q8", "language", { state: "waiting" }),
        item("qwen-9b-vision", "vision", { state: "waiting" }),
        item("voice-fr", "voice", { state: "downloading" }, 0, 100, "fr"),
      ]),
    });
    expect(badge(root, "12gb")).toBe("En attente");
    expect(find(choice(root, "12gb"), ".track").classList.contains("still")).toBe(true);
  });

  it("keeps the old server's failure on screen while the new model downloads", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, { hud: store.state, send: core({ status: "accepted" }, CATALOGUE_LIST).send });
    await settle();
    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install("running", [
        item("qwen-9b-q8", "language", { state: "downloading" }),
        item("qwen-9b-vision", "vision", { state: "waiting" }),
      ]),
    });
    publish({ type: "model.health", health: { state: "down", reason: "oom" } });
    expect(find(root, "[role=status].live").textContent).toContain("Le modèle ne répond plus");
  });

  it("announces a card's state from the region mounted with the section", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    publish({ type: "model.health", health: { state: "ready" } });
    const root = render(ModelSection, { hud: store.state, send: core().send });
    await settle();
    const live = find(root, "[role=status].live");

    publish({ type: "model.health", health: { state: "stopped" } });
    expect(live.textContent).toContain("Le modèle est arrêté.");
  });

  it("marks a brought profile active on server ready without waiting on models.state", async () => {
    const brought: ModelProfile = {
      name: "custom",
      origin: { kind: "brought", modelPath: "C:\\Users\\me\\model.gguf" },
      baseUrl: "http://127.0.0.1:8080",
      model: "model.gguf",
      mmproj: null,
      ctxSize: 32768,
      local: true,
    };
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const root = render(ModelSection, {
      hud: store.state,
      send: core({ status: "accepted" }, { status: "profiles", profiles: [brought], active: "custom" }).send,
    });
    await settle();

    publish({ type: "models.state", install: install("checking", []) });
    publish({ type: "model.health", health: { state: "ready" } });
    expect(badge(root, "custom")).toBe("Actif");
  });

  it("does not apply a radio choice when Enter is pressed on a download button", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    const { send, sent } = core({ status: "accepted" }, CATALOGUE_LIST);
    const root = render(ModelSection, { hud: store.state, send });
    await settle();

    publish({ type: "profile.changed", profile: "12gb" });
    publish({
      type: "models.state",
      install: install(
        "running",
        [
          item("qwen-9b-q8", "language", { state: "downloading" }, 4_200_000_000, 18_000_000_000),
          item("qwen-9b-vision", "vision", { state: "waiting" }, 0, 1_200_000_000),
        ],
        180_000,
      ),
    });

    // Arrow to `8gb` without applying, then press Enter on « Mettre en pause ».
    const card8 = find<HTMLInputElement>(root, 'input[value="8gb"]');
    card8.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    card8.checked = true;
    card8.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();

    button(choice(root, "12gb"), "Mettre en pause").dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    );
    await settle();
    expect(sent.filter((c) => c.type === "profile.select")).toEqual([]);
  });

  it("moves the choice with the arrow keys without switching, and applies it on Enter", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    publish({ type: "model.health", health: { state: "ready" } });
    const { send, sent } = core();
    const root = render(ModelSection, { hud: store.state, send });
    await settle();
    const light = find<HTMLInputElement>(root, 'input[value="light"]');

    // What a browser does on ArrowDown: the key, then the next radio checked.
    light.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    light.checked = true;
    light.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(sent.filter((c) => c.type === "profile.select")).toEqual([]);
    expect(find(root, ".apply button").textContent?.trim()).toBe("Utiliser ce modèle");

    light.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await settle();
    expect(sent.filter((c) => c.type === "profile.select")).toEqual([{ type: "profile.select", profile: "light" }]);
    expect(badge(root, "light")).toBe("En cours");
    expect(root.querySelector(".apply")).toBeNull();
  });

  it("puts the choice back and says why when the core refuses", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    publish({ type: "model.health", health: { state: "ready" } });
    const root = render(ModelSection, {
      hud: store.state,
      send: core({ status: "rejected", error: { code: "invalid_argument", reason: "a model switch is already running" } }).send,
    });
    await settle();

    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect([badge(root, "standard"), badge(root, "light")]).toEqual(["Actif", ""]);
    expect(find(root, "[role=status].live").textContent).toContain("Un changement de modèle est déjà en cours.");
  });

  it("puts the choice back when the core cannot be reached", async () => {
    const store = new HudStore({ now: () => 0 });
    const publish = publisher(store);
    publish({ type: "model.health", health: { state: "ready" } });
    const root = render(ModelSection, { hud: store.state, send: core(new Error("not in Tauri")).send });
    await settle();
    find<HTMLInputElement>(root, 'input[value="light"]').click();
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
    expect(root.textContent).toContain("Jarvis ne répond pas");
  });

  it("says when the profiles cannot be read, and reads them again on demand", async () => {
    const store = new HudStore({ now: () => 0 });
    let answer: CommandOutcome = { status: "rejected", error: { code: "unavailable", command: "profile.list" } };
    const send: Send = async () => answer;
    const root = render(ModelSection, { hud: store.state, send });
    await settle();
    expect(find(root, "[role=alert]").textContent).toBe("Jarvis n'a pas pu lire les modèles.");
    answer = MANUAL_LIST;
    find(root, "button").click();
    await settle();
    expect(radios(root)).toEqual({ standard: true, light: false });
  });
});
