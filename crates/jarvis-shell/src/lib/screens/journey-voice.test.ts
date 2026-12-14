// The « Langue et voix » step's view logic: the languages offered,
// the voices of the chosen one, and the settings change each choice sends.
import { describe, expect, it } from "vitest";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { settings } from "../stores/test/settings";
import {
  chosenVoice,
  mayChoose,
  settingsForLanguage,
  settingsForVoice,
  voiceChoices,
} from "./journey-voice";

const VOICES: VoiceInfo[] = [
  { id: "estelle", lang: "fr", name: "Estelle", installed: true },
  { id: "azelma", lang: "en", name: "Azelma", installed: true },
  { id: "louise", lang: "fr", name: "Louise", installed: false },
  { id: "claire", lang: "fr", name: "Claire", installed: true },
];

describe("the language and voice step's choices", () => {
  it("lists the downloaded voices of the settings' language only, in the manifest's order", () => {
    expect(voiceChoices(VOICES, settings())).toEqual([
      { id: "estelle", name: "Estelle", installed: true },
      { id: "claire", name: "Claire", installed: true },
    ]);
    expect(voiceChoices(VOICES, settings({ language: "en" }))).toEqual([
      { id: "azelma", name: "Azelma", installed: true },
    ]);
  });

  it("keeps the voice in use while its model downloads, and no other voice to download", () => {
    const first = VOICES.map((voice) => (voice.id === "estelle" ? { ...voice, installed: false } : voice));
    expect(voiceChoices(first, settings())).toEqual([
      { id: "estelle", name: "Estelle", installed: false },
      { id: "claire", name: "Claire", installed: true },
    ]);
  });

  it("takes the voice the settings name, else the language's first one, the core's default", () => {
    expect(chosenVoice(VOICES, settings())?.id).toBe("estelle");
    expect(chosenVoice(VOICES, settings({ language: "en" }))?.id).toBe("azelma");
    expect(chosenVoice(VOICES, settings({ voices: { fr: "claire" } }))?.id).toBe("claire");
    expect(chosenVoice([], settings())).toBeNull();
  });

  it("takes the language's default voice when the settings name one the list lacks or of another language", () => {
    expect(chosenVoice(VOICES, settings({ voices: { fr: "une-voix-hors-liste" } }))?.id).toBe("estelle");
    expect(chosenVoice(VOICES, settings({ voices: { fr: "azelma" } }))?.id).toBe("estelle");
    expect(voiceChoices(VOICES, settings({ voices: { fr: "une-voix-hors-liste" } })).map((one) => one.id)).toEqual([
      "estelle",
      "claire",
    ]);
  });

  it("lets only a downloaded voice be chosen", () => {
    expect(mayChoose({ id: "estelle", name: "Estelle", installed: true })).toBe(true);
    expect(mayChoose({ id: "louise", name: "Louise", installed: false })).toBe(false);
  });

  it("changes the language alone, and the voice of the current language alone", () => {
    const before = settings({ voices: { fr: "estelle", en: "azelma" }, idleTimeoutMs: 5000 });

    const french = settingsForLanguage(before, "en");
    expect(french).toEqual({ ...before, language: "en" });

    const voice = settingsForVoice({ ...before, language: "en" }, "azelma");
    expect(voice).toEqual({ ...before, language: "en", voices: { fr: "estelle", en: "azelma" } });
    expect(voice.language).toBe("en");
    expect(voice.idleTimeoutMs).toBe(5000);
  });
});
