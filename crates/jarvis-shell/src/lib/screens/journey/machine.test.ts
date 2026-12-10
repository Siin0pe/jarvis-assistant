// The machine step's view (JAR-264): what the core found of the card, its
// memory and the driver, never guessed by the HUD, and what to do when one of
// them is not enough.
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

  it("never makes up a value the driver did not give", () => {
    const view = machineView(
      machine({
        card: { name: null, vramTotalMib: null, vramFreeMib: null, driverVersion: null },
      }),
    );

    expect(view?.facts.map((fact) => fact.value)).toEqual([
      "Non communiqué",
      "Non communiqué",
      "Non communiqué",
    ]);
  });

  it("says what to do without an NVIDIA card", () => {
    const view = machineView(machine({ card: null, proposedProfile: "4gb" }));

    expect(view?.facts).toEqual([]);
    expect(view?.advice).toEqual([
      "Aucune carte NVIDIA détectée : Jarvis tournera sur le processeur, plus lentement. Pour en profiter pleinement, installe une carte NVIDIA, puis relance Jarvis.",
    ]);
  });

  it("says what to do when the memory is below the smallest model", () => {
    const view = machineView(
      machine({
        card: {
          name: "NVIDIA GeForce GTX 1650",
          vramTotalMib: 3_583,
          vramFreeMib: 3_000,
          driverVersion: "580.65.06",
        },
        proposedProfile: "4gb",
        belowSmallestTier: true,
      }),
    );

    expect(view?.advice).toEqual([
      "La mémoire vidéo de ta carte est sous le plus petit modèle : il tournera en partie sur le processeur, plus lentement. Tu peux continuer ainsi, ou utiliser une carte avec plus de mémoire.",
    ]);
  });

  it("says the driver version the core reports as the minimum", () => {
    const view = machineView(machine({ driverTooOld: true, driverMinimum: 600 }));

    expect(view?.advice).toEqual([
      "Ton pilote NVIDIA est trop ancien : la version 600 ou plus récente est nécessaire. Mets-le à jour, puis relance Jarvis.",
    ]);
  });

  it("keeps both pieces of advice when both apply", () => {
    const view = machineView(machine({ belowSmallestTier: true, driverTooOld: true }));

    expect(view?.advice).toHaveLength(2);
    expect(view?.advice[0]).toContain("sous le plus petit modèle");
    expect(view?.advice[1]).toContain("trop ancien");
  });

  it("shows nothing before the core read the machine", () => {
    expect(machineView(null)).toBeNull();
  });
});
