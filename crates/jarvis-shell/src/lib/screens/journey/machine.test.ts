// The machine step's view: what the core found of the card, the processor
// and the memory, never guessed by the HUD, and what follows or what to do
// when the card is not enough or could not be read.
import { describe, expect, it } from "vitest";
import type { MachineState } from "../../protocol/MachineState";
import { gigabytes, machineView, processorName } from "./machine";

function machine(overrides: Partial<MachineState> = {}): MachineState {
  return {
    card: {
      name: "NVIDIA GeForce RTX 5080",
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
    broughtModelMaxMib: 15_279,
    recommendedRecognition: "medium",
    ...overrides,
  };
}

describe("the machine the core found", () => {
  it("reads the card, the processor and the memory, their names and their figures", () => {
    const view = machineView(machine());

    expect(view?.parts).toEqual([
      {
        key: "card",
        label: "Carte graphique",
        name: "NVIDIA GeForce RTX 5080",
        figures: [{ value: "16", unit: "Go de mémoire vidéo" }],
        detail: "Pilote 580.65.06",
      },
      {
        key: "processor",
        label: "Processeur",
        name: "AMD Ryzen 9 9950X",
        figures: [
          { value: "16", unit: "cœurs" },
          { value: "32", unit: "fils" },
        ],
        detail: null,
      },
      { key: "memory", label: "Mémoire vive", name: null, figures: [{ value: "64", unit: "Go" }], detail: null },
    ]);
    expect(view?.advice).toEqual([]);
  });

  it("counts a memory in whole gigabytes, as the core does", () => {
    expect(gigabytes(16_303)).toBe("16");
    expect(gigabytes(6_144)).toBe("6");
    expect(gigabytes(3_583)).toBe("3");
    expect(gigabytes(65_154)).toBe("64");
  });

  it("reads a processor's name without its trademark signs and what the figures say", () => {
    expect(processorName("AMD Ryzen 9 9950X 16-Core Processor")).toBe("AMD Ryzen 9 9950X");
    expect(processorName("Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz")).toBe("Intel Core i5-9400F");
    expect(processorName("13th Gen Intel(R) Core(TM) i9-13900K")).toBe("13th Gen Intel Core i9-13900K");
    expect(processorName("Intel(R) Core(TM) Ultra 7 155U")).toBe("Intel Core Ultra 7 155U");
    expect(processorName("Apple M2 Pro")).toBe("Apple M2 Pro");
    expect(processorName("  (R) ")).toBeNull();
  });

  it("says one core and one thread in the singular", () => {
    const view = machineView(machine({ processor: { name: null, cores: 1, threads: 1, avx2: true } }));

    expect(view?.parts.find((part) => part.key === "processor")?.figures).toEqual([
      { value: "1", unit: "cœur" },
      { value: "1", unit: "fil" },
    ]);
  });

  it("never makes up a value the driver did not give, and sends the choice to the next step", () => {
    const view = machineView(
      machine({ card: { name: null, vramTotalMib: null, vramFreeMib: null, driverVersion: null } }),
    );

    expect(view?.parts[0]).toEqual({ key: "card", label: "Carte graphique", name: null, figures: [], detail: null });
    expect(view?.advice).toEqual([
      "Jarvis n'a pas pu lire la mémoire vidéo : choisis ton modèle toi-même.",
    ]);
  });

  it("shows only what the system gave of the processor and the memory", () => {
    const partial = machineView(machine({ processor: { name: "Apple M2", cores: null, threads: null, avx2: true } }));
    expect(partial?.parts.find((part) => part.key === "processor")).toEqual({
      key: "processor",
      label: "Processeur",
      name: "Apple M2",
      figures: [],
      detail: null,
    });

    const none = machineView(
      machine({ processor: { name: null, cores: null, threads: null, avx2: true }, memoryTotalMib: null }),
    );
    expect(none?.parts.map((part) => part.key)).toEqual(["card"]);
  });

  it("offers the selected GPU backend without applying CUDA driver advice to AMD", () => {
    for (const [name, backend] of [["AMD Radeon RX 6800 XT", "Vulkan"], ["NVIDIA RTX", "CUDA"]]) {
      const view = machineView(machine({card: { name: name + " · " + backend, vramTotalMib: 16368, vramFreeMib: 15000, driverVersion: null }}));
      expect(view?.advice[0]).toContain(backend);
      expect(view?.parts[0]?.figures[0]?.value).toBe("16");
    }
  });

  it("offers CPU when no accelerated device is available", () => {
    const view = machineView(machine({ card: null, proposedProfile: "4gb" }));

    expect(view?.parts.map((part) => part.key)).toEqual(["processor", "memory"]);
    expect(view?.advice).toEqual([
      "Mode processeur. Pour accélérer les réponses, installe le pilote AMD avec Vulkan ou le pilote NVIDIA avec CUDA, puis relance Jarvis.",
    ]);
  });

  it("says what follows when the memory is below the smallest model", () => {
    expect(machineView(machine({ proposedProfile: "4gb", belowSmallestTier: true }))?.advice).toEqual([
      "Ta carte est un peu juste : les réponses seront plus lentes.",
    ]);
  });

  it("says the driver version the core reports as the minimum", () => {
    expect(machineView(machine({ driverTooOld: true, driverMinimum: 600 }))?.advice).toEqual([
      "Mets à jour ton pilote NVIDIA (version 600 ou plus), puis relance Jarvis.",
    ]);
  });

  it("keeps both pieces of advice when both apply", () => {
    const advice = machineView(machine({ belowSmallestTier: true, driverTooOld: true }))?.advice;

    expect(advice).toHaveLength(2);
    expect(advice?.[0]).toContain("un peu juste");
    expect(advice?.[1]).toContain("pilote NVIDIA");
  });

  it("shows nothing before the core read the machine", () => {
    expect(machineView(null)).toBeNull();
  });
});
