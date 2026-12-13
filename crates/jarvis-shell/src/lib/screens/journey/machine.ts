// The machine step's view: what the core read of the card, its memory and
// its driver, and what follows or what to do when one of them is not enough
// or could not be read (ADR-0072). Pure: the step only renders these. Every
// value comes from `OnboardingState.machine`; the HUD guesses none of it.

import type { MachineState } from "../../protocol/MachineState";
import { texts } from "../../texts";

/** The three facts the step shows, by their role in the row. */
export type MachineFactKey = "card" | "memory" | "driver";

/** One fact of the machine: its label and the value the core reported. */
export interface MachineFact {
  key: MachineFactKey;
  label: string;
  value: string;
}

/** What the step shows: the card's facts, and one sentence per problem. */
export interface MachineView {
  /** Empty when there is no card: only the advice is shown then. */
  facts: MachineFact[];
  /** One sentence per problem, each saying what follows or what to do. */
  advice: string[];
}

const gigabytes = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });

/**
 * A card's memory in whole gigabytes, rounded as the core counts it
 * (`policy::whole_gib`): a driver reserves a little, so an RTX 5080 of
 * 16 GiB reports 16 303 MiB.
 */
export function memoryText(mib: number): string {
  return `${gigabytes.format(Math.round(mib / 1024))} ${texts.telemetry.units.gigabytes}`;
}

/**
 * The machine to show, from the core's state; `null` before the core read
 * it, so the step says it is reading instead of inventing a machine. A card
 * the core found always shows its three facts, a value the driver did not
 * give included; a card or a memory it could not read sends the user to the
 * next step to choose the model.
 */
export function machineView(machine: MachineState | null): MachineView | null {
  if (machine === null) return null;
  const card = machine.card;
  if (card === null) return { facts: [], advice: [texts.journey.machine.advice.noCard] };
  const unknown = texts.journey.machine.unknown;
  const facts: MachineFact[] = [
    { key: "card", label: texts.journey.machine.facts.card, value: card.name ?? unknown },
    {
      key: "memory",
      label: texts.journey.machine.facts.memory,
      value: card.vramTotalMib === null ? unknown : memoryText(card.vramTotalMib),
    },
    { key: "driver", label: texts.journey.machine.facts.driver, value: card.driverVersion ?? unknown },
  ];
  const advice: string[] = [];
  if (card.vramTotalMib === null) advice.push(texts.journey.machine.advice.memoryUnread);
  if (machine.belowSmallestTier) advice.push(texts.journey.machine.advice.belowSmallest);
  if (machine.driverTooOld) advice.push(texts.journey.machine.advice.driverTooOld(machine.driverMinimum));
  return { facts, advice };
}
