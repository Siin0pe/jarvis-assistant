// The voice section's pure rules (JAR-151): which copy of the settings
// counts, the microphone list and the voices (JAR-171).
import { describe, expect, it } from "vitest";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { inputDevice, microphoneOptions, newest, SYSTEM_MICROPHONE, voiceInUse, voiceOptions, withVoice } from "./voice";

const at = (revision: number) => ({ revision }) as CoreSettings;

describe("newest", () => {
  it("keeps the higher revision, whichever came first", () => {
    expect(newest(at(4), at(5))?.revision).toBe(5);
    expect(newest(at(6), at(5))?.revision).toBe(6);
    expect(newest(null, at(2))?.revision).toBe(2);
    expect(newest(at(3), null)?.revision).toBe(3);
    expect(newest(null, null)).toBeNull();
  });
});

describe("microphoneOptions", () => {
  const devices = [
    { id: "a", name: "Interne", isDefault: true },
    { id: "b", name: "Casque", isDefault: false },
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

  it("lists the language's voices, the chosen one choosable even when it is to download", () => {
    expect(voiceOptions(voices, "fr", "fr-a")).toEqual([
      { value: "fr-a", label: "A" },
      { value: "fr-b", label: "C (à télécharger)", disabled: true },
    ]);
    expect(voiceOptions(voices, "fr", "fr-b")[1]).toEqual({ value: "fr-b", label: "C (à télécharger)", disabled: false });
    expect(voiceOptions(voices, "fr", "gone").at(-1)).toEqual({ value: "gone", label: "gone (absente)" });
    // The list not read: the chosen voice alone, as is.
    expect(voiceOptions(null, "fr", "fr-b")).toEqual([{ value: "fr-b", label: "fr-b" }]);
    expect(voiceOptions(null, "fr", null)).toEqual([]);
  });

  it("changes one language's voice and keeps the others", () => {
    expect(withVoice(settings({ en: "en-a" }), "fr-b")).toEqual({ en: "en-a", fr: "fr-b" });
  });
});
