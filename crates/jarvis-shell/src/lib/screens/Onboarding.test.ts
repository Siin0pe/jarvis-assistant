// The first launch's screen (JAR-158): the models' progress, a failure and
// its retry, and « Continuer » once every model is ready.
// @vitest-environment happy-dom
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { Lang } from "../protocol/Lang";
import type { ModelPart } from "../protocol/ModelPart";
import { find, render } from "../ui/test/mount";
import Onboarding from "./Onboarding.svelte";

function item(part: ModelPart, status: ModelItemStatus, done = 0, total = 100, lang: Lang | null = null): ModelItem {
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

const failed = () =>
  install("failed", [
    item("language", { state: "failed", failure: "server" }, 7_400_000_000, 11_600_000_000),
    item("listening", { state: "ready" }, 10, 10),
  ]);

const ready = () =>
  install("ready", [
    item("language", { state: "ready" }, 11_600_000_000, 11_600_000_000),
    item("listening", { state: "ready" }, 10, 10),
  ]);

function sink(): { sent: Command[]; send: Send } {
  const sent: Command[] = [];
  const send: Send = async (command) => {
    sent.push(command);
    return { status: "accepted" };
  };
  return { sent, send };
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (!found) throw new Error(`nothing says ${label}`);
  return found;
}

describe("the first launch's screen", () => {
  it("shows the models' progress as the mockup, with the core's time left", () => {
    const root = render(Onboarding, { install: downloading() });
    expect(find(root, "h1").textContent).toBe("Jarvis s'installe");
    expect(root.textContent).toContain("8,1 Go sur 13,4 Go");
    expect(root.textContent).toContain("environ 3 minutes");
    expect(root.textContent).toContain("Modèle de langage");
    expect(root.textContent).toContain("Vision (pour regarder l'écran)");
    expect(root.textContent).toContain("Écoute et reconnaissance vocale");
    expect(root.textContent).toContain("Voix française");
    expect(root.textContent).toContain("En cours");
    expect(root.textContent).toContain("En attente");
    expect(root.textContent).toContain("Prêt");

    const bar = find(root, '[role="progressbar"]');
    expect(bar.getAttribute("aria-valuetext")).toBe("8,1 Go sur 13,4 Go");
    expect(bar.getAttribute("aria-valuenow")).toBe("60");
  });

  it("reads the models before the core lists them", () => {
    const root = render(Onboarding, { install: null });
    expect(root.textContent).toContain("Lecture des modèles…");
    expect(find(root, '[role="progressbar"]').hasAttribute("aria-valuenow")).toBe(false);
    expect(button(root, "Continuer").disabled).toBe(true);
  });

  it("stops saying it reads the models once they could not be read", () => {
    const root = render(Onboarding, { install: { ...install("failed", []), error: "folder" } });
    expect(root.textContent).not.toContain("Lecture des modèles…");
    expect(root.querySelector('[role="progressbar"]')).toBeNull();
    expect(find(root, '[role="alert"]').textContent).toBe("Jarvis ne peut pas écrire dans le dossier des modèles. Vérifie ses droits, puis réessaie.");
    expect(button(root, "Réessayer").disabled).toBe(false);
  });

  it("shows a failed download and retries it", async () => {
    const { sent, send } = sink();
    const root = render(Onboarding, { install: failed(), send });
    expect(root.textContent).toContain("Erreur");
    expect(find(root, '[role="alert"]').textContent).toBe("Le serveur de téléchargement ne répond pas. Vérifie ta connexion, puis réessaie.");

    button(root, "Réessayer").click();
    await new Promise((done) => setTimeout(done, 0));
    flushSync();
    expect(sent).toEqual([{ type: "models.download" }]);
  });

  it("shows a paused download and resumes it", async () => {
    const { sent, send } = sink();
    const root = render(Onboarding, { install: install("paused", [item("language", { state: "waiting" }, 5, 10)]), send });
    expect(root.textContent).toContain("Téléchargement en pause");

    button(root, "Reprendre").click();
    await new Promise((done) => setTimeout(done, 0));
    flushSync();
    expect(sent).toEqual([{ type: "models.download" }]);
  });

  it("enables « Continuer » once every model is ready, and leaves the first launch", () => {
    const waiting = render(Onboarding, { install: downloading() });
    expect(button(waiting, "Continuer").disabled).toBe(true);

    let continued = 0;
    const done = render(Onboarding, { install: ready(), oncontinue: () => (continued += 1) });
    const next = button(done, "Continuer");
    expect(next.disabled).toBe(false);
    next.click();
    expect(continued).toBe(1);
  });

  it("installs the light profile from its link", async () => {
    const { sent, send } = sink();
    const root = render(Onboarding, { install: downloading(), send });
    button(root, "Installer plutôt le modèle léger").click();
    await new Promise((done) => setTimeout(done, 0));
    flushSync();
    expect(sent).toEqual([{ type: "profile.select", profile: "light" }]);
  });
});
