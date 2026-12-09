// What the voice section shows, read from the core's settings, microphones
// (JAR-151) and voices (JAR-171). Pure: the section only renders these and sends what
// they build.

import type { SelectOption } from "../ui/Select.svelte";
import type { AudioDevice } from "../protocol/AudioDevice";
import type { CommandError } from "../protocol/CommandError";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { texts } from "../texts";

/** The settings the section edits; the others are sent back as read. */
export type VoiceChange = Partial<Pick<CoreSettings, "wakeWord" | "wakeThreshold" | "inputDevice" | "voices">>;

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
 * another choice than the one in use. Until the list comes (`null`), or when
 * it failed, only the chosen microphone is shown, as is: the core may well
 * have it (JAR-247).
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
      return texts.voice.refused.invalid(error.reason);
    default:
      return texts.voice.refused.other(error.code);
  }
}

/**
 * The voice the core speaks the settings' language with: the one the settings
 * name, else the language's first voice of `voice.list`, its default (as the
 * core chooses). `null` when the core lists none for it.
 */
export function voiceInUse(voices: readonly VoiceInfo[], settings: CoreSettings): string | null {
  const lang = settings.language;
  return settings.voices[lang] ?? voices.find((voice) => voice.lang === lang)?.id ?? null;
}

/**
 * The voice list of `lang`: each voice of `voice.list` that reads it, by the
 * name the manifest gives it. A voice whose model is not downloaded is shown,
 * marked, and cannot be chosen. A voice the settings name but the core no
 * longer lists stays, marked absent, so the list never shows another choice
 * than the one in use. Until the list comes (`null`), or when it failed, only
 * the chosen voice is shown, as is: the core may well have it.
 */
export function voiceOptions(
  voices: readonly VoiceInfo[] | null,
  lang: CoreSettings["language"],
  chosen: string | null,
): SelectOption<string>[] {
  if (voices === null) return chosen === null ? [] : [{ value: chosen, label: chosen }];
  const options: SelectOption<string>[] = voices
    .filter((voice) => voice.lang === lang)
    .map((voice) =>
      voice.installed
        ? { value: voice.id, label: voice.name }
        : { value: voice.id, label: texts.voice.toDownload(voice.name), disabled: voice.id !== chosen },
    );
  if (chosen !== null && !options.some((option) => option.value === chosen)) {
    options.push({ value: chosen, label: texts.voice.absentVoice(chosen) });
  }
  return options;
}

/** The settings' voices with `id` chosen for the settings' language, the others kept. */
export function withVoice(settings: CoreSettings, id: string): CoreSettings["voices"] {
  return { ...settings.voices, [settings.language]: id };
}

/** Why `voice.test` was refused, for the user: the core's reason, in their language, else its code. */
export function testRefusalText(error: CommandError): string {
  return texts.voice.testRefused("reason" in error ? error.reason : error.code);
}
