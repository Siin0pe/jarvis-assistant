// The « Langue et voix » step's view logic (ADR-0072): the languages
// the journey offers, the voices `models.lock` lists for the chosen one, the
// voice the core speaks it with, and the settings change each choice sends.
// Pure: the step only renders these (ADR-0005).

import type { CoreSettings } from "../protocol/CoreSettings";
import type { Lang } from "../protocol/Lang";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { voiceInUse } from "../settings/voice";

/** The languages the journey offers: French and English (EF-03). */
export const LANGUAGES: readonly Lang[] = ["fr", "en"];

/** One row of the voice list: a voice of `voice.list`, by its manifest name. */
export type VoiceChoice = Pick<VoiceInfo, "id" | "name" | "installed">;

/**
 * The voice the core speaks the settings' language with (`voiceInUse`), as
 * `voice.list` gives it. `null` when the core lists no voice for that
 * language.
 */
export function chosenVoice(
  voices: readonly VoiceInfo[],
  settings: CoreSettings,
): VoiceChoice | null {
  const id = voiceInUse(voices, settings);
  const listed = voices.find((voice) => voice.id === id);
  return listed === undefined ? null : { id: listed.id, name: listed.name, installed: listed.installed };
}

/**
 * The voices of the settings' language a row shows, in the manifest's order:
 * each one downloaded, and the voice in use while its model downloads. A
 * voice the user cannot choose is never shown.
 */
export function voiceChoices(
  voices: readonly VoiceInfo[],
  settings: CoreSettings,
): VoiceChoice[] {
  const chosen = chosenVoice(voices, settings);
  return voices
    .filter((voice) => voice.lang === settings.language)
    .filter((voice) => voice.installed || voice.id === chosen?.id)
    .map((voice) => ({ id: voice.id, name: voice.name, installed: voice.installed }));
}

/** Whether `voice` may be chosen: its model is downloaded. */
export function mayChoose(voice: VoiceChoice): boolean {
  return voice.installed;
}

/** The settings with `lang` chosen; the voices of the other languages stay. */
export function settingsForLanguage(settings: CoreSettings, lang: Lang): CoreSettings {
  return { ...settings, language: lang };
}

/** The settings with `id` as the voice of the settings' language. */
export function settingsForVoice(settings: CoreSettings, id: string): CoreSettings {
  return { ...settings, voices: { ...settings.voices, [settings.language]: id } };
}
