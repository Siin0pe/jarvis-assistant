// The language of the HUD and of the answers (`CoreSettings::language`),
// shared by the journey's screens and the settings.

import type { CoreSettings } from "../protocol/CoreSettings";
import type { Lang } from "../protocol/Lang";

/** The settings with `lang` chosen; the voices of the other languages stay. */
export function settingsForLanguage(settings: CoreSettings, lang: Lang): CoreSettings {
  return { ...settings, language: lang };
}
