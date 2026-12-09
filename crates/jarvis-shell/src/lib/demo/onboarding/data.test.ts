// The onboarding mockups (JAR-255): the seven steps the ticket asks for, the
// four error cases, and the rule that no model name, size or speed is shown
// as real. Front test, run by `npm test`.
import { describe, expect, it } from "vitest";

import {
  DOWNLOAD_FAILED,
  DOWNLOAD_ITEMS,
  ERRORS,
  MODELS,
  SHORTCUTS,
  STEPS,
  THEMES,
  isError,
  nextStep,
  previousStep,
  stepFrom,
  stepNumber,
  stepOf,
  themeFrom,
} from "./data";

describe("the steps of the first launch", () => {
  it("follows the ticket's seven steps, in order", () => {
    expect(STEPS.map((step) => step.key)).toEqual([
      "bienvenue",
      "machine",
      "modele",
      "langue_voix",
      "micro",
      "telechargement",
      "pret",
    ]);
    expect(STEPS.map((step) => step.label)).toEqual([
      "Bienvenue",
      "La machine",
      "Le modèle",
      "Langue et voix",
      "Micro et mot-clé",
      "Téléchargement",
      "Prêt",
    ]);
  });

  it("gives every step a title and a line of explanation", () => {
    for (const step of STEPS) {
      expect(step.title.trim()).not.toBe("");
      expect(step.lead.trim()).not.toBe("");
    }
  });

  it("holds the four error cases the ticket names", () => {
    expect(ERRORS.map((step) => step.key)).toEqual([
      "erreur_gpu",
      "erreur_vram",
      "erreur_micro",
      "erreur_telechargement",
    ]);
    for (const step of ERRORS) expect(isError(step.key)).toBe(true);
  });

  it("places every error case on the step it belongs to", () => {
    expect(ERRORS.map((step) => stepNumber(step.key))).toEqual([2, 2, 5, 6]);
    expect(STEPS.map((step) => stepNumber(step.key))).toEqual([1, 2, 3, 4, 5, 6, 7]);
  });
});

describe("the fake model catalogue", () => {
  it("marks every name, size and speed as an example", () => {
    for (const model of MODELS) {
      expect(model.title).toMatch(/\(exemple\)/);
      expect(model.size).toMatch(/\(exemple\)/);
      expect(model.speed).toMatch(/\(exemple\)/);
    }
  });

  it("preselects exactly one model that fits the detected video memory", () => {
    const fitting = MODELS.filter((model) => model.fits);
    expect(fitting.map((model) => model.key)).toEqual(["4", "8"]);
    expect(fitting.filter((model) => model.recommended)).toHaveLength(1);
  });

  it("offers the sizes the ticket lists", () => {
    expect(MODELS.map((model) => model.key)).toEqual(["4", "8", "12", "16", "32"]);
  });
});

describe("the other example content", () => {
  it("shows a download progress and a failed download, each marked as an example", () => {
    for (const item of [...DOWNLOAD_ITEMS, DOWNLOAD_FAILED]) expect(item.label).toMatch(/\(exemple\)/);
    expect(DOWNLOAD_ITEMS.some((item) => item.state === "working")).toBe(true);
    expect(DOWNLOAD_FAILED.state).toBe("error");
  });

  it("shows the core's default shortcuts", () => {
    expect(SHORTCUTS).toEqual([
      { label: "Parler à Jarvis", keys: ["Ctrl", "Espace"] },
      { label: "Mettre en pause", keys: ["Ctrl", "Maj", "P"] },
      { label: "Arrêter Jarvis", keys: ["Ctrl", "Maj", "S"] },
    ]);
  });
});

describe("reading a mockup address", () => {
  it("takes the step and the theme from their names", () => {
    expect(stepFrom("erreur_vram")).toBe("erreur_vram");
    expect(stepFrom("pret")).toBe("pret");
    expect(themeFrom("light")).toBe("light");
    expect(THEMES).toEqual(["dark", "light"]);
  });

  it("starts on the first step and the dark theme when nothing names one", () => {
    expect(stepFrom(null)).toBe("bienvenue");
    expect(themeFrom(null)).toBe("dark");
    expect(stepFrom("nowhere")).toBe("bienvenue");
    expect(themeFrom("blue")).toBe("dark");
  });

  it("moves from a step to the next and back, and nowhere past the ends", () => {
    expect(nextStep("bienvenue")).toBe("machine");
    expect(previousStep("machine")).toBe("bienvenue");
    expect(nextStep("pret")).toBeNull();
    expect(previousStep("bienvenue")).toBeNull();
  });

  it("leads an error case back to its step and on to the way out", () => {
    expect(nextStep("erreur_gpu")).toBe("modele");
    expect(previousStep("erreur_gpu")).toBe("machine");
    expect(nextStep("erreur_micro")).toBe("telechargement");
    expect(previousStep("erreur_telechargement")).toBe("telechargement");
  });

  it("finds the text of each step", () => {
    expect(stepOf("bienvenue").title).toBe("Bienvenue dans Jarvis");
  });
});
