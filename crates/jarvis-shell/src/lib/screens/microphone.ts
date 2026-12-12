// The microphone and wake-word step's view logic (ADR-0072): which
// microphone the list shows chosen, how long the step waits for one
// « Jarvis », whether a `listen.woke` is the one it counts, and the level it
// draws. Pure: the step only renders these.

import type { AudioDevice } from "../protocol/AudioDevice";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { WakeSource } from "../protocol/WakeSource";
import { SYSTEM_MICROPHONE } from "../settings/voice";
import type { Since } from "../stores/hud";

/**
 * How long the step waits for one « Jarvis » before it offers to retry or
 * pass: 8 s, **proposed** (docs/rules/numbers.md): the spec's
 * `idleTimeoutMs`, the silence after « Jarvis » said alone before Jarvis goes
 * back to rest (§6.1), so the step waits exactly as long as a real wake of
 * its name holds.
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

/**
 * Whether Jarvis can hear his name yet: he finds it in the recognizer's
 * transcript (ADR-0080), so every listening model `models.state` lists (the
 * speech detector, the recognizer) must be installed; the voice opens its
 * listening once they are (JAR-91). Before the first `models.state`, the
 * step waits as it always did.
 */
export function hearsName(install: ModelInstall | null): boolean {
  if (install === null) return true;
  return install.items
    .filter((item) => item.part === "listening")
    .every((item) => item.status.state === "ready");
}

/** The level drawn, 0 to 100: the core's own value, clamped. */
export function levelPercent(level: number): number {
  if (!Number.isFinite(level)) return 0;
  return Math.round(Math.min(100, Math.max(0, level)));
}
