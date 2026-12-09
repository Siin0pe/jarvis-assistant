// The core's settings as a test sets them (JAR-246): the defaults a fresh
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
    wakeThreshold: 50,
    inputDevice: null,
    voices: {},
    voiceOutput: true,
    echoCancellation: true,
    thinking: false,
    memory: true,
    quietHours: null,
    autoUpdateCheck: true,
    updateChannel: "live",
    reducedMotion: false,
    showTelemetry: true,
    shortcuts: { wake: "Control+Space", pause: "Control+Shift+KeyP", stop: "Control+Shift+KeyS" },
    ...overrides,
  };
}
