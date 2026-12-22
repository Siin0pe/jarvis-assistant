// The machine step's view: what the core read of the graphics card, the
// processor and the memory, and what follows or what to do when the card is
// not enough or could not be read (ADR-0072). Pure: the step only renders
// these. Every value comes from `OnboardingState.machine`; the HUD guesses
// none of it, and a value the system did not give is not shown.

import type { MachineState } from "../../protocol/MachineState";
import { texts } from "../../texts";

/** The three parts of the machine the step shows, in its order. */
export type MachinePartKey = "card" | "processor" | "memory";

/** A number shown large, with its unit beside it: « 16 » « cœurs ». */
export interface MachineFigure {
  value: string;
  unit: string;
}

/** One part of the machine: what it is, its name, its figures. */
export interface MachinePart {
  key: MachinePartKey;
  label: string;
  /** The hardware's name, `null` when the system did not give it. */
  name: string | null;
  figures: MachineFigure[];
  /** A smaller line under the name: the card's driver. */
  detail: string | null;
}

/** What the step shows: the parts read, and one sentence per problem. */
export interface MachineView {
  /** Only the parts the core read something of. */
  parts: MachinePart[];
  /** One sentence per problem, each saying what follows or what to do. */
  advice: string[];
}

const whole = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });

/**
 * A memory in whole gigabytes, rounded as the core counts it
 * (`policy::whole_gib`): a driver reserves a little, so an RTX 5080 of
 * 16 GiB reports 16 303 MiB.
 */
export function gigabytes(mib: number): string {
  return whole.format(Math.round(mib / 1024));
}

/**
 * The processor's name as a person reads it: the system's string without
 * its trademark signs, its « 16-Core Processor » and its « CPU @ 3.60GHz »,
 * which the figures beside it already say. `null` when nothing is left.
 */
export function processorName(raw: string): string | null {
  const name = raw
    .replace(/\((?:R|TM)\)|[®™]/giu, "")
    .replace(/\s+(?:\d+-Core\s+)?Processor\s*$/iu, "")
    .replace(/\s+(?:CPU\s+)?@.*$/iu, "")
    .replace(/\s+CPU\s*$/iu, "")
    .replace(/\s+/gu, " ")
    .trim();
  return name.length > 0 ? name : null;
}

/**
 * The machine to show, from the core's state; `null` before the core read
 * it, so the step says it is reading instead of inventing a machine. A card
 * or a memory it could not read sends the user to the next step to choose
 * the model.
 */
export function machineView(machine: MachineState | null): MachineView | null {
  if (machine === null) return null;
  const words = texts.journey.machine;
  const parts: MachinePart[] = [];
  const advice: string[] = [];
  const card = machine.card;
  if (card === null) {
    advice.push(words.advice.noCard);
  } else {
    parts.push({
      key: "card",
      label: words.parts.card,
      name: card.name,
      figures:
        card.vramTotalMib === null ? [] : [{ value: gigabytes(card.vramTotalMib), unit: words.units.videoMemory }],
      detail: card.driverVersion === null ? null : words.driver(card.driverVersion),
    });
    if (card.name?.endsWith(" · Vulkan")) advice.push(words.advice.vulkan);
    if (card.name?.endsWith(" · CUDA")) advice.push(words.advice.cuda);
    if (card.vramTotalMib === null) advice.push(words.advice.memoryUnread);
    if (machine.belowSmallestTier) advice.push(words.advice.belowSmallest);
    if (machine.driverTooOld) advice.push(words.advice.driverTooOld(machine.driverMinimum));
  }
  const processor = machine.processor;
  if (processor !== null) {
    const figures: MachineFigure[] = [];
    if (processor.cores !== null) {
      figures.push({ value: whole.format(processor.cores), unit: words.units.cores(processor.cores) });
    }
    if (processor.threads !== null) {
      figures.push({ value: whole.format(processor.threads), unit: words.units.threads(processor.threads) });
    }
    const name = processor.name === null ? null : processorName(processor.name);
    if (name !== null || figures.length > 0) {
      parts.push({ key: "processor", label: words.parts.processor, name, figures, detail: null });
    }
  }
  if (machine.memoryTotalMib !== null) {
    parts.push({
      key: "memory",
      label: words.parts.memory,
      name: null,
      figures: [{ value: gigabytes(machine.memoryTotalMib), unit: words.units.memory }],
      detail: null,
    });
  }
  return { parts, advice };
}
