// The voice section's pure rules (JAR-151): which copy of the settings
// counts, and the microphone list.
import { describe, expect, it } from "vitest";
import type { CoreSettings } from "../protocol/CoreSettings";
import { inputDevice, microphoneOptions, newest, SYSTEM_MICROPHONE } from "./voice";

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

  it("maps the system's choice to no device", () => {
    expect(inputDevice(SYSTEM_MICROPHONE)).toBeNull();
    expect(inputDevice("b")).toBe("b");
  });
});
