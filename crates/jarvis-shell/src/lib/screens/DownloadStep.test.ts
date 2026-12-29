// @vitest-environment happy-dom
// The journey's download step (ADR-0072): the progress of every
// model as `models.state` carries it, the pause and the resume, a failed
// model's words and its own « Réessayer », and the core's refusals.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { Lang } from "../protocol/Lang";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import { find, render } from "../ui/test/mount";
import DownloadStep from "./steps/DownloadStep.svelte";

function item(
  part: ModelPart,
  status: ModelItemStatus,
  done = 0,
  total = 100,
  lang: Lang | null = null,
): ModelItem {
  return { modelId: `${part}-${lang ?? "model"}`, part, lang, status, doneBytes: done, totalBytes: total };
}

function install(phase: InstallPhase, items: ModelItem[], remainingMs: number | null = null): ModelInstall {
  return {
    phase,
    items,
    doneBytes: items.reduce((sum, one) => sum + one.doneBytes, 0),
    totalBytes: items.reduce((sum, one) => sum + one.totalBytes, 0),
    remainingMs,
    error: null,
  };
}

const downloading = () =>
  install(
    "running",
    [
      item("language", { state: "downloading" }, 7_400_000_000, 11_600_000_000),
      item("vision", { state: "waiting" }, 0, 1_100_000_000),
      item("listening", { state: "ready" }, 475_276_334, 475_276_334),
      item("voice", { state: "ready" }, 226_846_855, 226_846_855, "fr"),
    ],
    180_000,
  );

const paused = () =>
  install("paused", [
    item("language", { state: "waiting" }, 7_400_000_000, 11_600_000_000),
    item("vision", { state: "waiting" }, 0, 1_100_000_000),
    item("listening", { state: "ready" }, 475_276_334, 475_276_334),
    item("voice", { state: "ready" }, 226_846_855, 226_846_855, "fr"),
  ]);

const failed = () =>
  install("failed", [
    item("language", { state: "failed", failure: "server" }, 7_400_000_000, 11_600_000_000),
    item("vision", { state: "ready" }, 1_100_000_000, 1_100_000_000),
    item("listening", { state: "ready" }, 475_276_334, 475_276_334),
  ]);

const ready = () =>
  install("ready", [
    item("language", { state: "ready" }, 11_600_000_000, 11_600_000_000),
    item("vision", { state: "ready" }, 1_100_000_000, 1_100_000_000),
    item("listening", { state: "ready" }, 475_276_334, 475_276_334),
  ]);

function sink(answer: CommandOutcome = { status: "accepted" }): { sent: Command[]; send: Send } {
  const sent: Command[] = [];
  const send: Send = async (command) => {
    sent.push(command);
    return answer;
  };
  return { sent, send };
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

describe("the journey's download step", () => {
  it("shows each model's bytes and the core's time left", () => {
    const root = render(DownloadStep, { install: downloading(), send: sink().send });

    expect(root.textContent).toContain("8,1 Go sur 13,4 Go");
    expect(root.textContent).toContain("environ 3 minutes");
    expect(root.textContent).toContain("Modèle de langage");
    expect(root.textContent).toContain("7,4 Go sur 11,6 Go");
    expect(root.textContent).toContain("Vision (pour regarder l'écran)");
    expect(root.textContent).toContain("0 Go sur 1,1 Go");
    expect(root.textContent).toContain("Écoute");
    expect(root.textContent).toContain("0,5 Go");
    expect(root.textContent).toContain("Voix française");
    expect(root.textContent).toContain("0,2 Go");
    expect(root.textContent).toContain("En cours");
    expect(root.textContent).toContain("En attente");
    expect(root.textContent).toContain("Prêt");

    const bar = find(root, '[role="progressbar"]');
    expect(bar.getAttribute("aria-valuetext")).toBe("8,1 Go sur 13,4 Go");
    expect(bar.getAttribute("aria-valuenow")).toBe("60");
    expect(button(root, "Mettre en pause").disabled).toBe(false);
  });

  it("reads the models before the core lists them, and pauses nothing yet", () => {
    const root = render(DownloadStep, { install: null, send: sink().send });

    expect(root.textContent).toContain("Lecture des modèles…");
    expect(find(root, '[role="progressbar"]').hasAttribute("aria-valuenow")).toBe(false);
    expect(() => button(root, "Mettre en pause")).toThrow("nothing says Mettre en pause");
    expect(() => button(root, "Réessayer")).toThrow("nothing says Réessayer");
  });

  it("says the models could not be read, and stops saying it reads them", () => {
    const root = render(DownloadStep, { install: { ...install("failed", []), error: "folder" }, send: sink().send });

    expect(root.textContent).not.toContain("Lecture des modèles…");
    expect(root.querySelector('[role="progressbar"]')).toBeNull();
    expect(find(root, '[role="alert"]').textContent).toBe("Jarvis ne peut pas écrire dans le dossier des modèles.");
    expect(button(root, "Réessayer").disabled).toBe(false);
  });

  it("pauses a running download and resumes a paused one, at the bytes kept", async () => {
    const running = sink();
    const going = render(DownloadStep, { install: downloading(), send: running.send });
    button(going, "Mettre en pause").click();
    await settled();
    expect(running.sent).toEqual([{ type: "models.pause" }]);

    const held = sink();
    const stopped = render(DownloadStep, { install: paused(), send: held.send });
    expect(stopped.textContent).toContain("Téléchargement en pause");
    expect(stopped.textContent).toContain("7,4 Go sur 11,6 Go");
    button(stopped, "Reprendre").click();
    await settled();
    expect(held.sent).toEqual([{ type: "models.download" }]);
  });

  it("says what to do about a failed model, with one retry under the list", async () => {
    const { sent, send } = sink();
    const root = render(DownloadStep, { install: failed(), send });

    expect(find(root, '[role="alert"]').textContent).toBe("Le serveur ne répond pas : vérifie ta connexion.");
    const retries = [...root.querySelectorAll("button")].filter((one) => one.textContent?.trim() === "Réessayer");
    expect(retries).toHaveLength(1);
    expect(retries[0].getAttribute("aria-label")).toBe("Réessayer les modèles en échec");
    // Under the list, not under a row: the core resumes every model left.
    expect(retries[0].closest("li")).toBeNull();
    expect(root.textContent).not.toContain("Le téléchargement s'est arrêté.");

    retries[0].click();
    await settled();
    expect(sent).toEqual([{ type: "models.download" }]);
  });

  it("offers one retry, not one per row, when two models failed", async () => {
    const { sent, send } = sink();
    const two = install("failed", [
      item("language", { state: "failed", failure: "server" }, 7_400_000_000, 11_600_000_000),
      item("vision", { state: "failed", failure: "damaged" }, 0, 1_100_000_000),
    ]);
    const root = render(DownloadStep, { install: two, send });

    const retries = [...root.querySelectorAll("button")].filter((one) => one.textContent?.trim() === "Réessayer");
    expect(retries).toHaveLength(1);
    expect(root.querySelectorAll('li [role="alert"]')).toHaveLength(2);

    retries[0].click();
    await settled();
    expect(sent).toEqual([{ type: "models.download" }]);
  });

  it("offers no retry while the run goes on for another model, then one once it ended", () => {
    const items = [
      item("language", { state: "failed", failure: "server" }, 7_400_000_000, 11_600_000_000),
      item("voice", { state: "downloading" }, 0, 226_846_855, "fr"),
    ];
    const going = render(DownloadStep, { install: install("running", items), send: sink().send });
    expect(going.textContent).toContain("Le serveur ne répond pas : vérifie ta connexion.");
    expect(() => button(going, "Réessayer")).toThrow("nothing says Réessayer");

    const ended = render(DownloadStep, { install: install("failed", items), send: sink().send });
    expect(button(ended, "Réessayer").getAttribute("aria-label")).toBe("Réessayer les modèles en échec");
  });

  it("draws no sweeping glow on a paused or failed download, only on a running one", () => {
    const running = render(DownloadStep, { install: downloading(), send: sink().send });
    expect(running.querySelector(".shine")).not.toBeNull();
    expect(find(running, ".track").classList.contains("still")).toBe(false);

    for (const stopped of [paused(), failed()]) {
      const root = render(DownloadStep, { install: stopped, send: sink().send });
      expect(root.querySelector(".shine")).toBeNull();
      expect(find(root, ".track").classList.contains("still")).toBe(true);
    }

    const calm = render(DownloadStep, { install: downloading(), send: sink().send, reducedMotion: true });
    expect(calm.querySelector(".shine")).toBeNull();
  });

  it("offers nothing to pause or retry once every model is ready", () => {
    const root = render(DownloadStep, { install: ready(), send: sink().send });

    expect(root.textContent).toContain("Terminé");
    expect(() => button(root, "Mettre en pause")).toThrow("nothing says Mettre en pause");
    expect(() => button(root, "Reprendre")).toThrow("nothing says Reprendre");
    expect(() => button(root, "Réessayer")).toThrow("nothing says Réessayer");
  });

  it("says why the core refused a command", async () => {
    const send: Send = async () => ({
      status: "rejected",
      error: { code: "unavailable", command: "models.pause" },
    });
    const root = render(DownloadStep, { install: downloading(), send });

    button(root, "Mettre en pause").click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe("Le téléchargement n'a pas changé. Réessaie dans un instant.");
  });

  it("keeps the focus in the step when the button pressed goes away", async () => {
    const root = render(DownloadStep, { install: downloading(), send: sink().send });
    const pause = button(root, "Mettre en pause");
    pause.focus();
    pause.click();
    await settled();

    expect(document.activeElement).toBe(find(root, ".progress"));
  });

  it("keeps the bar still when the core asks for less motion", () => {
    const still = render(DownloadStep, {
      install: downloading(),
      send: sink().send,
      reducedMotion: true,
    });
    expect(find(still, ".track").classList.contains("still")).toBe(true);

    const moving = render(DownloadStep, { install: downloading(), send: sink().send });
    expect(find(moving, ".track").classList.contains("still")).toBe(false);
  });
});
