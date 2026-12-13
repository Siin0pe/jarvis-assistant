// The machine step's advice: what follows, or what to do, when the card or
// its driver is not enough, from what the core found and never guessed.
import { describe, expect, it } from "vitest";
import type { MachineState } from "../../protocol/MachineState";
import { machineAdvice } from "./machine";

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
  it("says nothing of a machine that is enough", () => {
    expect(machineAdvice(machine())).toEqual([]);
  });

  it("says what follows without an NVIDIA card", () => {
    expect(machineAdvice(machine({ card: null, proposedProfile: "4gb" }))).toEqual([
      "Pas de carte NVIDIA : les réponses seront plus lentes.",
    ]);
  });

  it("says what follows when the memory is below the smallest model", () => {
    expect(machineAdvice(machine({ proposedProfile: "4gb", belowSmallestTier: true }))).toEqual([
      "Ta carte est un peu juste : les réponses seront plus lentes.",
    ]);
  });

  it("says the driver version the core reports as the minimum", () => {
    expect(machineAdvice(machine({ driverTooOld: true, driverMinimum: 600 }))).toEqual([
      "Ton pilote NVIDIA est trop ancien : la version 600 ou plus récente est nécessaire. Mets-le à jour, puis relance Jarvis.",
    ]);
  });

  it("keeps both pieces of advice when both apply", () => {
    const advice = machineAdvice(machine({ belowSmallestTier: true, driverTooOld: true }));

    expect(advice).toHaveLength(2);
    expect(advice?.[0]).toContain("un peu juste");
    expect(advice?.[1]).toContain("trop ancien");
  });

  it("shows nothing before the core read the machine", () => {
    expect(machineAdvice(null)).toBeNull();
  });
});
