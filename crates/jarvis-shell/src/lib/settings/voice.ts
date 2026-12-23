// What the voice section shows, read from the core's settings, microphones
// and voices. Pure: the section only renders these and sends what
// they build.

import type { SelectOption } from "../ui/Select.svelte";
import type { AudioDevice } from "../protocol/AudioDevice";
import type { CommandError } from "../protocol/CommandError";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { texts } from "../texts";

/** The settings the section edits; the others are sent back as read. */
export type VoiceChange = Partial<Pick<CoreSettings, "wakeWord" | "pushToTalk" | "inputDevice" | "voices">>;

/** The value of the microphone list that follows the system's default. */
export const SYSTEM_MICROPHONE = "";

/**
 * The microphone list: the system's default first, then each microphone of
 * `audio.devices` by its name. A microphone the settings name but the core
 * no longer lists stays in the list, marked absent, so the list never shows
 * another choice than the one in use. Until the list comes (`null`), or when
 * it failed, only the chosen microphone is shown, as is: the core may well
 * have it.
 */
export function microphoneOptions(devices: readonly AudioDevice[] | null, chosen: string | null): SelectOption<string>[] {
  const options: SelectOption<string>[] = [{ value: SYSTEM_MICROPHONE, label: texts.voice.systemMicrophone }];
  if (devices === null) {
    if (chosen !== null) options.push({ value: chosen, label: chosen });
    return options;
  }
  for (const device of devices) {
    options.push({ value: device.id, label: device.isDefault ? texts.voice.defaultDevice(device.name) : device.name });
  }
  if (chosen !== null && !devices.some((device) => device.id === chosen)) {
    options.push({ value: chosen, label: texts.voice.absentDevice(chosen) });
  }
  return options;
}

/**
 * When a noise suppressor reshapes the voice on the microphone in use (the
 * one the settings name, or the system's default while they follow it):
 * the direct microphone to offer instead, the system's default when it is
 * direct, else the first direct one listed, `null` when none is. `null`
 * when the microphone in use is direct, or not listed.
 */
export function processedMicrophone(
  devices: readonly AudioDevice[] | null,
  chosen: string | null,
): { direct: AudioDevice | null } | null {
  const inUse = devices?.find((device) => (chosen === null ? device.isDefault : device.id === chosen));
  if (devices === null || inUse === undefined || !inUse.processed) return null;
  const direct = devices.filter((device) => !device.processed);
  return { direct: direct.find((device) => device.isDefault) ?? direct[0] ?? null };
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
    case "voice_unavailable":
      return texts.voice.refused.invalid;
    default:
      return texts.voice.refused.other;
  }
}

/**
 * The voice the core speaks the settings' language with, as the core chooses
 * it: the one the settings name when `voice.list` has it for that language,
 * else the language's first voice, its default. `null` when the core lists
 * none for it.
 */
export function voiceInUse(voices: readonly VoiceInfo[], settings: CoreSettings): string | null {
  const lang = settings.language;
  const ofLang = voices.filter((voice) => voice.lang === lang);
  const named = settings.voices[lang];
  return ofLang.find((voice) => voice.id === named)?.id ?? ofLang[0]?.id ?? null;
}

/**
 * The voice list of `lang`: each downloaded voice of `voice.list` that reads
 * it, by the name the manifest gives it, and the voice in use while its model
 * downloads, marked. A voice the user cannot choose is never offered. Until
 * the list comes (`null`), or when it failed, only the chosen voice is shown,
 * as is: the core may well have it.
 */
export function voiceOptions(
  voices: readonly VoiceInfo[] | null,
  lang: CoreSettings["language"],
  chosen: string | null,
): SelectOption<string>[] {
  if (voices === null) return chosen === null ? [] : [{ value: chosen, label: chosen }];
  return voices
    .filter((voice) => voice.lang === lang && (voice.installed || voice.id === chosen))
    .map((voice) =>
      voice.installed
        ? { value: voice.id, label: voice.name }
        : { value: voice.id, label: texts.voice.downloading(voice.name) },
    );
}

/** The settings' voices with `id` chosen for the settings' language, the others kept. */
export function withVoice(settings: CoreSettings, id: string): CoreSettings["voices"] {
  return { ...settings.voices, [settings.language]: id };
}

/**
 * Why `voice.test` was refused, for the user. The core refuses it with
 * `invalid_argument` only while it answers (`Refusal::StillAnswering`).
 */
export function testRefusalText(error: CommandError): string {
  return error.code === "invalid_argument" ? texts.voice.testBusy : texts.voice.testRefused;
}
