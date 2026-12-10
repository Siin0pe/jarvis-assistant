// The « Langue et voix » step's view logic (JAR-266, ADR-0072): the languages
// the journey offers, the voices `models.lock` lists for the chosen one, the
// voice the core speaks it with, and the settings change each choice sends.
// Pure: the step only renders these (ADR-0005).

import type { CoreSettings } from "../protocol/CoreSettings";
import type { Lang } from "../protocol/Lang";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { voiceInUse } from "../settings/voice";

/** The languages the journey offers: French and English (EF-03). */
export const LANGUAGES: readonly Lang[] = ["fr", "en"];

/** One row of the voice list. */
export interface VoiceChoice {
  /** The value of `CoreSettings.voices` that chooses it. */
  id: string;
  /** The name the manifest gives it, or its id when the list lacks it. */
  name: string;
  /** Its model is downloaded: only such a voice can be chosen. */
  installed: boolean;
  /** The settings name it but `voice.list` no longer lists it. */
  absent: boolean;
}

/**
 * The voice the core speaks the settings' language with: the one the settings
 * name, else the language's first voice of `models.lock`, its default. `null`
 * when the core lists no voice for that language. A voice the settings name
 * but the list lacks is kept, marked absent, so the step never shows another
 * voice as chosen than the one in use.
 */
export function chosenVoice(
  voices: readonly VoiceInfo[],
  settings: CoreSettings,
): VoiceChoice | null {
  const id = voiceInUse(voices, settings);
  if (id === null) return null;
  const listed = voices.find((voice) => voice.id === id);
  if (listed === undefined) {
    return { id, name: id, installed: false, absent: true };
  }
  return { id, name: listed.name, installed: listed.installed, absent: false };
}

/**
 * The voices of the settings' language, in the manifest's order, the chosen
 * one included even when `voice.list` no longer has it.
 */
export function voiceChoices(
  voices: readonly VoiceInfo[],
  settings: CoreSettings,
): VoiceChoice[] {
  const rows: VoiceChoice[] = voices
    .filter((voice) => voice.lang === settings.language)
    .map((voice) => ({
      id: voice.id,
      name: voice.name,
      installed: voice.installed,
      absent: false,
    }));
  const chosen = chosenVoice(voices, settings);
  if (chosen !== null && !rows.some((row) => row.id === chosen.id)) {
    rows.push(chosen);
  }
  return rows;
}

/** Whether `voice` may be chosen: its model is downloaded and the core lists it. */
export function mayChoose(voice: VoiceChoice): boolean {
  return voice.installed && !voice.absent;
}

/** The settings with `lang` chosen; the voices of the other languages stay. */
export function settingsForLanguage(settings: CoreSettings, lang: Lang): CoreSettings {
  return { ...settings, language: lang };
}

/** The settings with `id` as the voice of the settings' language. */
export function settingsForVoice(settings: CoreSettings, id: string): CoreSettings {
  return { ...settings, voices: { ...settings.voices, [settings.language]: id } };
}
