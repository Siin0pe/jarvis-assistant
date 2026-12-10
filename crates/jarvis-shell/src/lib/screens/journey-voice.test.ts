// The « Langue et voix » step's view logic (JAR-266): the languages offered,
// the voices of the chosen one, and the settings change each choice sends.
import { describe, expect, it } from "vitest";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import {
  chosenVoice,
  LANGUAGES,
  mayChoose,
  settingsForLanguage,
  settingsForVoice,
  voiceChoices,
} from "./journey-voice";

const VOICES: VoiceInfo[] = [
  { id: "estelle", lang: "fr", name: "Estelle", installed: true },
  { id: "azelma", lang: "en", name: "Azelma", installed: true },
  { id: "coqui", lang: "fr", name: "Coqui CSS10", installed: false },
];

describe("the language and voice step's choices", () => {
  it("offers French and English, each in its own name", () => {
    expect(LANGUAGES).toEqual(["fr", "en"]);
    expect(texts.journey.voiceStep.languages).toEqual({ fr: "Français", en: "Anglais" });
  });

  it("lists the voices of the settings' language only, in the manifest's order", () => {
    expect(voiceChoices(VOICES, settings())).toEqual([
      { id: "estelle", name: "Estelle", installed: true, absent: false },
      { id: "coqui", name: "Coqui CSS10", installed: false, absent: false },
    ]);
    expect(voiceChoices(VOICES, settings({ language: "en" }))).toEqual([
      { id: "azelma", name: "Azelma", installed: true, absent: false },
    ]);
  });

  it("takes the voice the settings name, else the language's first one, the core's default", () => {
    expect(chosenVoice(VOICES, settings())?.id).toBe("estelle");
    expect(chosenVoice(VOICES, settings({ language: "en" }))?.id).toBe("azelma");
    expect(chosenVoice(VOICES, settings({ voices: { fr: "coqui" } }))?.id).toBe("coqui");
    expect(chosenVoice([], settings())).toBeNull();
  });

  it("keeps a voice the settings name but the list lacks, marked absent", () => {
    const gone = settings({ voices: { fr: "voix-disparue" } });
    expect(chosenVoice(VOICES, gone)).toEqual({
      id: "voix-disparue",
      name: "voix-disparue",
      installed: false,
      absent: true,
    });
    expect(voiceChoices(VOICES, gone).at(-1)).toEqual({
      id: "voix-disparue",
      name: "voix-disparue",
      installed: false,
      absent: true,
    });
  });

  it("lets only a downloaded, listed voice be chosen", () => {
    expect(mayChoose({ id: "estelle", name: "Estelle", installed: true, absent: false })).toBe(true);
    expect(mayChoose({ id: "coqui", name: "Coqui", installed: false, absent: false })).toBe(false);
    expect(mayChoose({ id: "gone", name: "gone", installed: true, absent: true })).toBe(false);
  });

  it("changes the language alone, and the voice of the current language alone", () => {
    const before = settings({ voices: { fr: "estelle", en: "azelma" }, wakeThreshold: 70 });

    const french = settingsForLanguage(before, "en");
    expect(french).toEqual({ ...before, language: "en" });

    const voice = settingsForVoice({ ...before, language: "en" }, "azelma");
    expect(voice).toEqual({ ...before, language: "en", voices: { fr: "estelle", en: "azelma" } });
    expect(voice.language).toBe("en");
    expect(voice.wakeThreshold).toBe(70);
  });
});
