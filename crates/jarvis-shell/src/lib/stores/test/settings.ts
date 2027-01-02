// The core's settings as a test sets them: the defaults a fresh
// `config.toml` gives, with the fields a test needs changed.

import type { CoreSettings } from "../../protocol/CoreSettings";

/** Settings with `overrides` applied to a fresh core's defaults. */
export function settings(overrides: Partial<CoreSettings> = {}): CoreSettings {
  return {
    revision: 1,
    language: "fr",
    idleTimeoutMs: 8_000,
    autoPauseMs: 60_000,
    followUpMs: 20_000,
    wakeWord: true,
    pushToTalk: false,
    inputDevice: null,
    voices: {},
    voiceOutput: true,
    echoCancellation: true,
    recognitionModel: "light",
    thinking: false,
    memory: true,
    quietHours: null,
    autoUpdateCheck: true,
    updateChannel: "live",
    reducedMotion: false,
    showTelemetry: true,
    functionBar: "left",
    display: { mode: "fullscreen", screen: null, resolution: null, windowSize: null, hiddenHomeLines: [], minimalView: false },
    screenReading: "fast",
    contextSize: "automatic",
    graphics: "automatic",
    toolSearch: true,
    shortcuts: { wake: "Control+Space", pause: "Control+Shift+KeyP", stop: "Control+Shift+KeyS" },
    ...overrides,
  };
}
