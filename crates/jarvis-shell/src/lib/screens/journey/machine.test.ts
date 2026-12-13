// The machine step's view: what the core found of the card, its memory and
// the driver, never guessed by the HUD, and what follows or what to do when
// one of them is not enough or could not be read.
import { describe, expect, it } from "vitest";
import type { MachineState } from "../../protocol/MachineState";
import { machineView, memoryText } from "./machine";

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
    broughtModelMaxMib: 15_279,
    ...overrides,
  };
}

describe("the machine the core found", () => {
  it("reads the card's name, its memory and the driver", () => {
    const view = machineView(machine());

    expect(view?.facts).toEqual([
      { key: "card", label: "Carte graphique", value: "NVIDIA GeForce RTX 5080" },
      { key: "memory", label: "Mémoire vidéo", value: "16 Go" },
      { key: "driver", label: "Pilote", value: "580.65.06" },
    ]);
    expect(view?.advice).toEqual([]);
  });

  it("counts the memory in whole gigabytes, as the core does", () => {
    expect(memoryText(16_303)).toBe("16 Go");
    expect(memoryText(6_144)).toBe("6 Go");
    expect(memoryText(3_583)).toBe("3 Go");
  });

  it("never makes up a value the driver did not give, and sends the choice to the next step", () => {
    const view = machineView(
      machine({ card: { name: null, vramTotalMib: null, vramFreeMib: null, driverVersion: null } }),
    );

    expect(view?.facts.map((fact) => fact.value)).toEqual(["Non communiqué", "Non communiqué", "Non communiqué"]);
    expect(view?.advice).toEqual([
      "Jarvis n'a pas pu lire la mémoire vidéo de ta carte : choisis ton modèle à l'étape suivante.",
    ]);
  });

  it("sends the choice to the next step without an NVIDIA card", () => {
    const view = machineView(machine({ card: null, proposedProfile: "4gb" }));

    expect(view?.facts).toEqual([]);
    expect(view?.advice).toEqual([
      "Jarvis n'a pas trouvé de carte NVIDIA : choisis ton modèle à l'étape suivante, les réponses seront plus lentes.",
    ]);
  });

  it("says what follows when the memory is below the smallest model", () => {
    expect(machineView(machine({ proposedProfile: "4gb", belowSmallestTier: true }))?.advice).toEqual([
      "Ta carte est un peu juste : les réponses seront plus lentes.",
    ]);
  });

  it("says the driver version the core reports as the minimum", () => {
    expect(machineView(machine({ driverTooOld: true, driverMinimum: 600 }))?.advice).toEqual([
      "Ton pilote NVIDIA est trop ancien : la version 600 ou plus récente est nécessaire. Mets-le à jour, puis relance Jarvis.",
    ]);
  });

  it("keeps both pieces of advice when both apply", () => {
    const advice = machineView(machine({ belowSmallestTier: true, driverTooOld: true }))?.advice;

    expect(advice).toHaveLength(2);
    expect(advice?.[0]).toContain("un peu juste");
    expect(advice?.[1]).toContain("trop ancien");
  });

  it("shows nothing before the core read the machine", () => {
    expect(machineView(null)).toBeNull();
  });
});
