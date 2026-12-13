// The machine step's view: what to do when the card or its driver is not
// enough (ADR-0072). Pure: the step only renders these. Every problem comes
// from `OnboardingState.machine`; the HUD guesses none of it.

import type { MachineState } from "../../protocol/MachineState";
import { texts } from "../../texts";

/**
 * One sentence per problem the core found, each saying what follows or what
 * the user can do; empty when the machine is fine. `null` before the core
 * read it, so the step says it is reading instead of inventing a machine.
 */
export function machineAdvice(machine: MachineState | null): string[] | null {
  if (machine === null) return null;
  if (machine.card === null) return [texts.journey.machine.advice.noCard];
  const advice: string[] = [];
  if (machine.belowSmallestTier) advice.push(texts.journey.machine.advice.belowSmallest);
  if (machine.driverTooOld) advice.push(texts.journey.machine.advice.driverTooOld(machine.driverMinimum));
  return advice;
}
