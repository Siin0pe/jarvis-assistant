// The microphone and wake-word step's view logic (JAR-267, ADR-0072): which
// microphone the list shows chosen, how long the step waits for one
// « Jarvis », whether a `listen.woke` is the one it counts, and the level it
// draws. Pure: the step only renders these.

import type { AudioDevice } from "../protocol/AudioDevice";
import type { WakeSource } from "../protocol/WakeSource";
import { SYSTEM_MICROPHONE } from "../settings/voice";
import type { Since } from "../stores/hud";

/**
 * How long the step waits for one « Jarvis » before it offers to retry or
 * pass: 8 s.
 *
 * **Proposed, to be confirmed by the human** (JAR-267): the spec's
 * `idleTimeoutMs`, the silence after « Jarvis » said alone before Jarvis goes
 * back to rest (§6.1, decided 2026-12-05, JAR-15), so the step waits exactly
 * as long as a real wake of its name holds. docs/rules/numbers.md's table carries
 * the same value and source.
 */
export const WAKE_WAIT_MS = 8_000;

/**
 * The microphone the list shows chosen: the one the settings name, or, while
 * they follow the system (`null`), the device the system says is its default
 * (ADR-0072: the default is preselected). The system-default entry stays in
 * the list, to follow whichever microphone the system uses later.
 */
export function chosenMicrophone(devices: readonly AudioDevice[] | null, chosen: string | null): string {
  if (chosen !== null) return chosen;
  return devices?.find((device) => device.isDefault)?.id ?? SYSTEM_MICROPHONE;
}

/**
 * Whether `woke` is a wake word the step has not counted yet. A wake that was
 * already there when the step opened is the step's starting point, not proof
 * that its microphone heard anything; a shortcut is not the microphone either
 * (ADR-0072: the step checks the wake word).
 */
export function isNewWakeWord(woke: Since<WakeSource> | null, seen: Since<WakeSource> | null): boolean {
  return woke !== null && woke !== seen && woke.value === "wake_word";
}

/** The level drawn, 0 to 100: the core's own value, clamped. */
export function levelPercent(level: number): number {
  if (!Number.isFinite(level)) return 0;
  return Math.round(Math.min(100, Math.max(0, level)));
}
