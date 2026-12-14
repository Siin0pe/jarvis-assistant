// The voice section's pure rules: the microphone list and the
// voices.
import { describe, expect, it } from "vitest";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import {
  inputDevice,
  microphoneOptions,
  processedMicrophone,
  SYSTEM_MICROPHONE,
  voiceInUse,
  voiceOptions,
  withVoice,
} from "./voice";

describe("microphoneOptions", () => {
  const devices = [
    { id: "a", name: "Interne", isDefault: true, processed: false },
    { id: "b", name: "Casque", isDefault: false, processed: false },
  ];

  it("puts the system's microphone first and marks the default", () => {
    expect(microphoneOptions(devices, null)).toEqual([
      { value: SYSTEM_MICROPHONE, label: "Micro du système" },
      { value: "a", label: "Interne (par défaut)" },
      { value: "b", label: "Casque" },
    ]);
  });

  it("keeps a chosen microphone the core no longer lists, marked absent", () => {
    expect(microphoneOptions(devices, "gone").at(-1)).toEqual({ value: "gone", label: "gone (absent)" });
    expect(microphoneOptions(devices, "b")).toHaveLength(3);
  });

  it("shows the chosen microphone as is while the list is unknown, never absent", () => {
    expect(microphoneOptions(null, "b")).toEqual([
      { value: SYSTEM_MICROPHONE, label: "Micro du système" },
      { value: "b", label: "b" },
    ]);
    expect(microphoneOptions(null, null)).toEqual([{ value: SYSTEM_MICROPHONE, label: "Micro du système" }]);
  });

  it("maps the system's choice to no device", () => {
    expect(inputDevice(SYSTEM_MICROPHONE)).toBeNull();
    expect(inputDevice("b")).toBe("b");
  });
});

describe("processedMicrophone", () => {
  const broadcast = { id: "nb", name: "Microphone (NVIDIA Broadcast)", isDefault: true, processed: true };
  const headset = { id: "h", name: "Casque", isDefault: false, processed: false };
  const builtIn = { id: "i", name: "Interne", isDefault: false, processed: false };

  it("offers the first direct microphone for a processed one followed as the default", () => {
    expect(processedMicrophone([broadcast, headset, builtIn], null)).toEqual({ direct: headset });
  });

  it("offers the system's default when it is direct", () => {
    const chosen = { ...broadcast, isDefault: false };
    expect(processedMicrophone([chosen, headset, { ...builtIn, isDefault: true }], "nb")).toEqual({
      direct: { ...builtIn, isDefault: true },
    });
  });

  it("says the microphone is processed even with no direct one to offer", () => {
    expect(processedMicrophone([broadcast], "nb")).toEqual({ direct: null });
  });

  it("says nothing of a direct microphone, nor before the list comes", () => {
    expect(processedMicrophone([broadcast, headset], "h")).toBeNull();
    expect(processedMicrophone(null, "nb")).toBeNull();
    expect(processedMicrophone([headset], "gone")).toBeNull();
  });
});

describe("voices", () => {
  const voices: VoiceInfo[] = [
    { id: "fr-a", lang: "fr", name: "A", installed: true },
    { id: "en-a", lang: "en", name: "B", installed: true },
    { id: "fr-b", lang: "fr", name: "C", installed: false },
  ];
  const settings = (chosen: CoreSettings["voices"], language: CoreSettings["language"] = "fr") =>
    ({ voices: chosen, language }) as CoreSettings;

  it("uses the settings' voice, else the language's first one, as the core does", () => {
    expect(voiceInUse(voices, settings({}))).toBe("fr-a");
    expect(voiceInUse(voices, settings({ fr: "fr-b" }))).toBe("fr-b");
    expect(voiceInUse(voices, settings({}, "en"))).toBe("en-a");
    expect(voiceInUse([], settings({}))).toBeNull();
  });

  it("uses the language's first voice when the settings name one the list lacks or of another language", () => {
    expect(voiceInUse(voices, settings({ fr: "une-voix-hors-liste" }))).toBe("fr-a");
    expect(voiceInUse(voices, settings({ fr: "en-a" }))).toBe("fr-a");
  });

  it("offers the downloaded voices, and the voice in use while it downloads, never another to download", () => {
    expect(voiceOptions(voices, "fr", "fr-a")).toEqual([{ value: "fr-a", label: "A" }]);
    expect(voiceOptions(voices, "fr", "fr-b")).toEqual([
      { value: "fr-a", label: "A" },
      { value: "fr-b", label: "C (en téléchargement)" },
    ]);
    // The list not read: the chosen voice alone, as is.
    expect(voiceOptions(null, "fr", "fr-b")).toEqual([{ value: "fr-b", label: "fr-b" }]);
    expect(voiceOptions(null, "fr", null)).toEqual([]);
  });

  it("changes one language's voice and keeps the others", () => {
    expect(withVoice(settings({ en: "en-a" }), "fr-b")).toEqual({ en: "en-a", fr: "fr-b" });
  });
});
