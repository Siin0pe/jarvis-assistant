// What the voice section shows, read from the core's settings and
// microphones (JAR-151). Pure: the section only renders these and sends what
// they build.

import type { SelectOption } from "../ui/Select.svelte";
import type { AudioDevice } from "../protocol/AudioDevice";
import type { CommandError } from "../protocol/CommandError";
import type { CoreSettings } from "../protocol/CoreSettings";
import { texts } from "../texts";

/** The settings the section edits; the others are sent back as read. */
export type VoiceChange = Partial<Pick<CoreSettings, "wakeWord" | "wakeThreshold" | "inputDevice">>;

/** The value of the microphone list that follows the system's default. */
export const SYSTEM_MICROPHONE = "";

/**
 * The newer of two copies of the settings, by revision: the answer to
 * `settings.get` and the last `settings.changed` may come in either order.
 */
export function newest(a: CoreSettings | null, b: CoreSettings | null): CoreSettings | null {
  if (a === null) return b;
  if (b === null) return a;
  return b.revision > a.revision ? b : a;
}

/**
 * The microphone list: the system's default first, then each microphone of
 * `audio.devices` by its name. A microphone the settings name but the core
 * no longer lists stays in the list, marked absent, so the list never shows
 * another choice than the one in use.
 */
export function microphoneOptions(devices: readonly AudioDevice[], chosen: string | null): SelectOption<string>[] {
  const options: SelectOption<string>[] = [{ value: SYSTEM_MICROPHONE, label: texts.voice.systemMicrophone }];
  for (const device of devices) {
    options.push({ value: device.id, label: device.isDefault ? texts.voice.defaultDevice(device.name) : device.name });
  }
  if (chosen !== null && !devices.some((device) => device.id === chosen)) {
    options.push({ value: chosen, label: texts.voice.absentDevice(chosen) });
  }
  return options;
}

/** The setting of `inputDevice` for a value of the list. */
export function inputDevice(value: string): string | null {
  return value === SYSTEM_MICROPHONE ? null : value;
}

/** Why `settings.update` or `voice.output` was refused, for the user. */
export function refusalText(error: CommandError): string {
  switch (error.code) {
    case "conflict":
      return texts.voice.refused.conflict;
    case "invalid_argument":
      return texts.voice.refused.invalid(error.reason);
    default:
      return texts.voice.refused.other(error.code);
  }
}
